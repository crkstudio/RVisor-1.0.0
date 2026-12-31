use super::*;
use anyhow::{bail, ensure};
use reqwest::{Url, blocking::Client, redirect::Policy};
use scraper::{Html, Selector};
use serde_json::Value;
use std::{
    io::{Read, Write},
    path::Path,
    time::{Duration, SystemTime},
};

const MAX_PAGE: u64 = 12 << 20;
const MAX_VIDEO: u64 = 2 << 30;
const ORIGINS: [&str; 3] = [
    "https://www.tiktok.com/",
    "https://x.com/",
    "https://www.instagram.com/",
];

fn allowed(site: usize, url: &Url) -> bool {
    let Some(host) = url.domain() else {
        return false;
    };
    let domains: &[&str] = match site {
        0 => &[
            "tiktok.com",
            "tiktokcdn.com",
            "tiktokcdn-us.com",
            "tiktokcdn-eu.com",
            "tiktokv.com",
            "tiktokv.us",
            "muscdn.com",
            "byteoversea.com",
        ],
        1 => &["x.com", "twitter.com", "twimg.com"],
        _ => &["instagram.com", "cdninstagram.com", "fbcdn.net"],
    };
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && domains
            .iter()
            .any(|d| host == *d || host.strip_suffix(d).is_some_and(|s| s.ends_with('.')))
}

fn client(site: usize) -> Result<Client> {
    Client::builder()
        .https_only(true)
        .cookie_store(true)
        .redirect(Policy::custom(move |attempt| {
            if attempt.previous().len() < 6 && allowed(site, attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .user_agent(concat!("Visor/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(600))
        .build()
        .context("No se pudo iniciar la conexión HTTPS.")
}

fn page(client: &Client, site: usize, url: &str) -> Result<(Url, String)> {
    let url = Url::parse(url)?;
    ensure!(allowed(site, &url), "Enlace no válido.");
    read_page(client, url, SITES[site].0)
}
fn read_page(client: &Client, url: Url, label: &str) -> Result<(Url, String)> {
    let response = client
        .get(url)
        .timeout(Duration::from_secs(22))
        .send()
        .map_err(|_| anyhow::anyhow!("No se pudo consultar la publicación. Revisá tu conexión."))?;
    ensure!(
        response.status().is_success(),
        "{} no permitió consultar la publicación ({}).",
        label,
        response.status().as_u16()
    );
    let final_url = response.url().clone();
    let mut bytes = Vec::new();
    response
        .take(MAX_PAGE + 1)
        .read_to_end(&mut bytes)
        .context("Respuesta incompleta.")?;
    ensure!(
        bytes.len() as u64 <= MAX_PAGE,
        "La página es demasiado grande."
    );
    Ok((final_url, String::from_utf8_lossy(&bytes).into_owned()))
}

fn push(out: &mut Vec<String>, value: &Value) {
    if let Some(s) = value.as_str()
        && s.starts_with("https://")
        && !out.iter().any(|v| v == s)
    {
        out.push(s.to_owned());
    }
}

fn tiktok(v: &Value, id: &str, out: &mut Vec<String>) {
    let item = v
        .pointer("/__DEFAULT_SCOPE__/webapp.video-detail/itemInfo/itemStruct")
        .or_else(|| v.get("ItemModule")?.get(id))
        .or_else(|| v.pointer("/props/pageProps/itemInfo/itemStruct"));
    if let Some(item) = item {
        if item["id"].as_str().is_some_and(|key| key != id) {
            return;
        }
        let video = &item["video"];
        push(out, &video["playAddr"]);
        if let Some(rates) = video["bitrateInfo"].as_array() {
            let mut rates: Vec<_> = rates
                .iter()
                .filter(|r| r["CodecType"].as_str().unwrap_or("h264") == "h264")
                .collect();
            rates.sort_by_key(|r| std::cmp::Reverse(r["Bitrate"].as_u64()));
            for rate in rates {
                push(out, &rate["PlayAddr"]["UrlList"][0]);
            }
        }
        push(out, &video["downloadAddr"]);
    }
}

fn instagram(v: &Value, id: &str, out: &mut Vec<String>) {
    match v {
        Value::Array(a) => {
            for child in a {
                instagram(child, id, out)
            }
        }
        Value::Object(obj) => {
            if v.get("shortcode")
                .or_else(|| v.get("code"))
                .and_then(Value::as_str)
                == Some(id)
            {
                instagram_video(v, out);
                for key in ["carousel_media", "edge_sidecar_to_children"] {
                    let items = &v[key];
                    if let Some(arr) = items.as_array().or_else(|| items["edges"].as_array()) {
                        for child in arr {
                            instagram_video(child.get("node").unwrap_or(child), out);
                        }
                    }
                }
                return;
            }
            for child in obj.values() {
                instagram(child, id, out)
            }
        }
        _ => {}
    }
}
fn instagram_video(v: &Value, out: &mut Vec<String>) {
    push(out, &v["video_url"]);
    if let Some(versions) = v["video_versions"].as_array() {
        for variant in versions {
            push(out, &variant["url"]);
        }
    }
}

fn twitter(v: &Value, out: &mut Vec<String>) {
    if let Some(media) = v["mediaDetails"].as_array() {
        for item in media {
            variants(&item["video_info"]["variants"], out);
        }
    }
    variants(&v["video"]["variants"], out);
}
fn variants(v: &Value, out: &mut Vec<String>) {
    let Some(list) = v.as_array() else { return };
    let mut mp4: Vec<_> = list
        .iter()
        .filter(|x| x["content_type"] == "video/mp4" || x["type"] == "video/mp4")
        .collect();
    mp4.sort_by_key(|x| std::cmp::Reverse(x["bitrate"].as_u64()));
    for x in mp4 {
        push(out, x.get("url").unwrap_or(&x["src"]));
    }
}

fn extract(site: usize, id: &str, body: &str) -> Vec<String> {
    let mut out = Vec::new();
    if site == 1
        && let Ok(json) = serde_json::from_str::<Value>(body)
    {
        if json["id_str"].as_str().is_none_or(|key| key == id) {
            twitter(&json, &mut out);
        }
        return out;
    }
    let html = Html::parse_document(body);
    for script in html.select(&Selector::parse("script").unwrap()) {
        let data = script.text().collect::<String>();
        if site == 2
            && let Some((_, raw)) = data.split_once(r#""contextJSON":"#)
            && let Some(Ok(context)) = serde_json::Deserializer::from_str(raw)
                .into_iter::<String>()
                .next()
            && let Ok(json) = serde_json::from_str::<Value>(&context)
        {
            if json.pointer("/context/copyright_blocked") == Some(&Value::Bool(true)) {
                return Vec::new();
            }
            instagram(&json, id, &mut out);
        }
        if let Ok(json) = serde_json::from_str::<Value>(data.trim()) {
            match site {
                0 => tiktok(&json, id, &mut out),
                2 => instagram(&json, id, &mut out),
                _ => {}
            }
        }
    }
    for node in
        html.select(&Selector::parse("meta[property], video[src], video source[src]").unwrap())
    {
        let src = match node.attr("property") {
            Some("og:video" | "og:video:url" | "og:video:secure_url") => node.attr("content"),
            None => node.attr("src"),
            _ => None,
        };
        if let Some(src) = src {
            push(&mut out, &Value::String(src.into()));
        }
    }
    out
}

// X identifies a public embed with the base-36 representation of its scaled post ID.
fn embed_key(id: &str) -> String {
    let x = id.parse::<f64>().unwrap_or_default() / 1e15 * std::f64::consts::PI;
    let mut n = x as u64;
    let mut digits = Vec::new();
    while n > 0 {
        digits.push((n % 36) as u32);
        n /= 36;
    }
    digits.reverse();
    let mut fraction = x.fract();
    let mut epsilon = (x.next_up() - x) / 2.;
    while fraction > epsilon && digits.len() < 24 {
        fraction *= 36.;
        epsilon *= 36.;
        digits.push(fraction as u32);
        fraction = fraction.fract();
        if fraction >= 0.5 && fraction + epsilon >= 1. {
            for digit in digits.iter_mut().rev() {
                *digit = (*digit + 1) % 36;
                if *digit != 0 {
                    break;
                }
            }
            break;
        }
    }
    digits
        .into_iter()
        .filter(|d| *d != 0)
        .filter_map(|d| char::from_digit(d, 36))
        .collect()
}

fn resolve(client: &Client, site: usize, id: &str, url: &str) -> Result<Vec<String>> {
    let mut links = Vec::new();
    match site {
        0 => {
            let (final_url, html) = page(client, site, url)?;
            let key = post(final_url.as_str()).map_or(id, |(_, k)| k);
            links = extract(site, key, &html);
            if links.is_empty()
                && key.bytes().all(|b| b.is_ascii_digit())
                && let Ok((_, embed)) = page(
                    client,
                    site,
                    &format!("https://www.tiktok.com/embed/v2/{key}"),
                )
            {
                links = extract(site, key, &embed);
            }
        }
        1 => {
            let api = format!(
                "https://cdn.syndication.twimg.com/tweet-result?id={id}&lang=en&token={}",
                embed_key(id)
            );
            let result = page(client, site, &api);
            if let Ok((_, body)) = &result {
                links = extract(site, id, body);
            }
            if links.is_empty()
                && let Ok((_, body)) = page(client, site, &format!("https://x.com/i/status/{id}"))
            {
                links = extract(site, id, &body);
            }
            if links.is_empty() {
                result?;
            }
        }
        _ => {
            let kind = if url.contains("/reel") { "reel" } else { "p" };
            let canonical = format!("https://www.instagram.com/{kind}/{id}/");
            let result = page(client, site, &canonical);
            if let Ok((_, body)) = &result {
                links = extract(site, id, body);
            }
            if links.is_empty()
                && let Ok((_, body)) = page(client, site, &format!("{canonical}embed/captioned/"))
            {
                links = extract(site, id, &body);
            }
            if links.is_empty() {
                result?;
            }
        }
    }
    links.retain(|u| Url::parse(u).is_ok_and(|url| allowed(site, &url)));
    ensure!(
        !links.is_empty(),
        "{} no ofreció un MP4 público. Puede requerir iniciar sesión o no contener video.",
        SITES[site].0
    );
    Ok(links)
}

fn twitter_alternative(client: &Client, id: &str) -> Result<Vec<String>> {
    let mut links = Vec::new();
    let api = format!("https://api.fxtwitter.com/status/{id}");
    let body = read_page(client, Url::parse(&api)?, "FxTwitter")?.1;
    let json: Value = serde_json::from_str(&body).context("Respuesta inválida de FxTwitter.")?;
    if json["tweet"]["id"].as_str() == Some(id)
        && let Some(videos) = json
            .pointer("/tweet/media/videos")
            .and_then(Value::as_array)
    {
        for video in videos {
            variants(&video["variants"], &mut links);
            push(&mut links, &video["url"]);
        }
    }

    links.retain(|u| Url::parse(u).is_ok_and(|url| allowed(1, &url)));
    ensure!(!links.is_empty(), "No hay MP4 disponible.");
    Ok(links)
}

#[derive(Debug)]
struct LocalWrite;
impl std::fmt::Display for LocalWrite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("No se pudo guardar el archivo. Verificá la carpeta de destino.")
    }
}

// Only contact the alternative after X has exhausted its own MP4 variants.
fn with_fallback<T>(
    site: usize,
    direct: Result<T>,
    alternative: impl FnOnce() -> Result<T>,
) -> Result<T> {
    match direct {
        Err(e) if site == 1 && !e.is::<LocalWrite>() => alternative(),
        result => result,
    }
}

fn save(
    mut input: impl Read,
    expected: Option<u64>,
    path: &Path,
    mut progress: impl FnMut(u64),
) -> Result<()> {
    ensure!(
        expected.is_none_or(|n| n <= MAX_VIDEO),
        "El video supera los 2 GiB."
    );
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("Carpeta inválida.")?)
        .context(LocalWrite)?;
    let mut header = [0; 12];
    input.read_exact(&mut header).context("Video incompleto.")?;
    ensure!(&header[4..8] == b"ftyp", "La respuesta no es un MP4.");
    tmp.write_all(&header).context(LocalWrite)?;
    let mut total = 12u64;
    let mut buffer = vec![0; 128 * 1024];
    let mut last = Instant::now();
    loop {
        let n = input
            .read(&mut buffer)
            .context("Se interrumpió la descarga.")?;
        if n == 0 {
            break;
        }
        total += n as u64;
        ensure!(total <= MAX_VIDEO, "El video supera los 2 GiB.");
        tmp.write_all(&buffer[..n]).context(LocalWrite)?;
        if last.elapsed() >= Duration::from_millis(200) {
            progress(total);
            last = Instant::now();
        }
    }
    ensure!(expected.is_none_or(|n| n == total), "Video incompleto.");
    validate_mp4(tmp.as_file_mut(), total)?;
    tmp.persist_noclobber(path).context(LocalWrite)?;
    Ok(())
}

fn validate_mp4(file: &mut std::fs::File, len: u64) -> Result<()> {
    use std::io::{Seek, SeekFrom};
    let (mut pos, mut movie, mut data) = (0, false, false);
    while pos < len {
        file.seek(SeekFrom::Start(pos))?;
        let mut header = [0; 8];
        file.read_exact(&mut header)
            .context("Cabecera MP4 incompleta.")?;
        let mut size = u32::from_be_bytes(header[..4].try_into()?) as u64;
        if size == 0 {
            size = len - pos;
        } else if size == 1 {
            let mut large = [0; 8];
            file.read_exact(&mut large)?;
            size = u64::from_be_bytes(large);
            ensure!(size >= 16, "Cabecera MP4 inválida.");
        }
        ensure!(size >= 8 && size <= len - pos, "El MP4 está incompleto.");
        movie |= &header[4..] == b"moov" && size > 8;
        data |= &header[4..] == b"mdat" && size > 8;
        pos += size;
    }
    ensure!(movie && data, "Faltan datos del video MP4.");
    Ok(())
}

pub(super) fn download(url: &str, bus: &Bus) -> Result<Option<PathBuf>> {
    let (site, id) = post(url).context("Enlace no compatible.")?;
    let Some(folder) = rfd::FileDialog::new()
        .set_title("Guardar video en…")
        .pick_folder()
    else {
        return Ok(None);
    };
    let notify = |text: String| bus.send(Event::DownloadProgress(text));
    notify(format!("Consultando {}…", SITES[site].0));
    let client = client(site)?;

    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)?
        .as_millis();
    let path = folder.join(format!(
        "{}-{stamp}.mp4",
        ["TikTok", "X", "Instagram"][site]
    ));
    let transfer = |links| transfer_mp4(&client, site, links, &path, &notify);
    let direct = resolve(&client, site, id, url).and_then(transfer);
    with_fallback(site, direct, || {
        notify("Buscando el video…".into());
        transfer(twitter_alternative(&client, id)?)
    })?;
    Ok(Some(path))
}

fn transfer_mp4(
    client: &Client,
    site: usize,
    links: Vec<String>,
    path: &Path,
    notify: &impl Fn(String),
) -> Result<()> {
    notify("Descargando MP4…".into());
    for link in links.into_iter().take(4) {
        let Ok(response) = client.get(link).header("Referer", ORIGINS[site]).send() else {
            continue;
        };
        if response.status() != reqwest::StatusCode::OK {
            continue;
        }
        if response
            .headers()
            .get("content-type")
            .and_then(|h| h.to_str().ok())
            .is_some_and(|s| s.starts_with("text/") || s.contains("json"))
        {
            continue;
        }
        let size = response.content_length();
        let saved = save(response, size, path, |n| {
            notify(match size {
                Some(len) if len > 0 => format!("Descargando… {} %", 100 * n / len),
                _ => format!("Descargando… {:.1} MiB", n as f64 / 1048576.),
            });
        });
        match saved {
            Err(e) if site == 1 && !e.is::<LocalWrite>() => continue,
            result => return result,
        }
    }
    bail!(
        "{} no permitió descargar el video. Probá con un enlace reciente.",
        SITES[site].0
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_fallback() {
        assert_eq!(with_fallback(1, Ok(1), || panic!()).unwrap(), 1);
        assert_eq!(
            with_fallback(1, Err(anyhow::anyhow!("403")), || Ok(2)).unwrap(),
            2
        );
        assert!(with_fallback::<()>(1, Err(anyhow::Error::msg(LocalWrite)), || panic!()).is_err());
        assert!(with_fallback::<()>(2, Err(anyhow::anyhow!("403")), || panic!()).is_err());
    }
    #[test]
    fn public_formats() {
        let tk = r#"<script id="__UNIVERSAL_DATA_FOR_REHYDRATION__">{"__DEFAULT_SCOPE__":{"webapp.video-detail":{"itemInfo":{"itemStruct":{"id":"123","video":{"playAddr":"https:\u002F\u002Fv.tiktokcdn.com\u002Fclip.mp4"}}}}}}</script>"#;
        assert_eq!(extract(0, "123", tk), ["https://v.tiktokcdn.com/clip.mp4"]);
        assert!(extract(0, "321", tk).is_empty());
        let ig = r#"<script type="application/json">{"items":[{"code":"ABC","carousel_media":[{"video_versions":[{"url":"https://v.cdninstagram.com/reel"}]}]},{"code":"DEF","video_url":"https://other"}]}</script>"#;
        assert_eq!(extract(2, "ABC", ig), ["https://v.cdninstagram.com/reel"]);
        assert_eq!(
            extract(
                2,
                "id",
                r#"<meta content="https://v.fbcdn.net/a?x=1&amp;y=2" property="og:video">"#
            ),
            ["https://v.fbcdn.net/a?x=1&y=2"]
        );
        let x = r#"{"mediaDetails":[{"video_info":{"variants":[{"content_type":"video/mp4","bitrate":1,"url":"https://video.twimg.com/low"},{"content_type":"video/mp4","bitrate":2,"url":"https://video.twimg.com/high"},{"content_type":"application/x-mpegURL","url":"https://video.twimg.com/hls"}]}}]}"#;
        assert_eq!(
            extract(1, "123", x),
            [
                "https://video.twimg.com/high",
                "https://video.twimg.com/low"
            ]
        );
        assert_eq!(embed_key("1460323737035677698"), "3jfqq1vhqna");
    }
    #[test]
    fn restricted_destinations() {
        for s in [
            "http://video.twimg.com/a",
            "https://twimg.com.fake.org/",
            "https://badexampletwimg.com",
            "https://localhost/",
            "https://127.0.0.1/",
            "https://x.com@evil.com/",
            "https://video.twimg.com:444/",
        ] {
            assert!(!allowed(1, &Url::parse(s).unwrap()));
        }
        assert!(allowed(
            1,
            &Url::parse("https://video.twimg.com/video.mp4").unwrap()
        ));
    }
    #[test]
    fn atomic_video() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("video.mp4");
        let data = b"\0\0\0\x0cftypisom\0\0\0\x09moovx\0\0\0\x09mdaty";
        for bad in [&b"<html>login please</html>"[..], &data[..data.len() - 1]] {
            assert!(save(bad, None, &path, |_| {}).is_err());
        }
        assert!(save(&data[..], Some(99), &path, |_| {}).is_err());
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
        save(&data[..], None, &path, |_| {}).unwrap();
        assert!(save(&data[..], None, &path, |_| {}).is_err());
        assert_eq!(std::fs::read(path).unwrap(), data);
    }
}

#[cfg(test)]
#[test]
#[ignore = "Requiere enlaces públicos en VISOR_POSTS"]
fn public_posts() {
    let mut failures = Vec::new();
    std::thread::scope(|scope| {
        let posts = std::env::var("VISOR_POSTS").unwrap();
        let handles = posts
            .split_whitespace()
            .map(|s| {
                let url = s.to_owned();
                scope.spawn(move || {
                    let (site, id) = post(&url).unwrap();
                    let http = client(site).unwrap();
                    let result = with_fallback(site, resolve(&http, site, id, &url), || {
                        twitter_alternative(&http, id)
                    });
                    if let Ok(links) = &result {
                        let status = http
                            .head(&links[0])
                            .header("Referer", ORIGINS[site])
                            .timeout(Duration::from_secs(12))
                            .send()
                            .map(|r| {
                                (
                                    r.status(),
                                    r.content_length(),
                                    r.headers().get("content-type").cloned(),
                                )
                            })
                            .map_err(|e| e.without_url());
                        println!("{id} HEAD {status:?}");
                    }
                    println!(
                        "{} {id}: {:?}",
                        SITES[site].0,
                        result.as_ref().map(Vec::len)
                    );
                    result.is_ok()
                })
            })
            .collect::<Vec<_>>();
        for h in handles {
            failures.push(!h.join().unwrap());
        }
    });
    assert!(!failures.is_empty() && !failures.contains(&true));
}

#[cfg(test)]
#[test]
fn local_mp4_sample() {
    let Ok(file) = std::fs::File::open("vendor/videos/test.mp4") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("muestra.mp4");
    let size = file.metadata().unwrap().len();
    save(file, Some(size), &path, |_| {}).unwrap();
    assert_eq!(
        std::fs::read(path).unwrap(),
        std::fs::read("vendor/videos/test.mp4").unwrap()
    );
}
