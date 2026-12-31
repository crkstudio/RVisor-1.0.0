use super::*;
use reqwest::blocking::Client;
use std::time::Duration;

const REPO: &str = "crkstudio/RVisor-1.0.0";
const LIMIT: u64 = 256 * 1024 * 1024;

#[derive(Debug)]
pub struct Release {
    pub(super) version: String,
    size: u64,
}

fn client(seconds: u64, redirects: reqwest::redirect::Policy) -> Result<Client> {
    Ok(Client::builder()
        .user_agent(concat!("RVisor/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .redirect(redirects)
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(seconds))
        .build()?)
}

fn parse(data: &[u8], current: &str) -> Result<Option<Release>> {
    let item: serde_json::Value = serde_json::from_slice(data)?;
    ensure!(
        item["draft"] == false && item["prerelease"] == false,
        "Versión no estable"
    );
    let v = item["tag_name"]
        .as_str()
        .and_then(|s| s.strip_prefix('v'))
        .context("Etiqueta incorrecta")?;
    let [a, b, c] = version(v)?;
    ensure!(v == format!("{a}.{b}.{c}"), "Etiqueta incorrecta");
    if [a, b, c] <= version(current)? {
        return Ok(None);
    }
    let filename = format!("Visor-{v}-x64.visor");
    let asset = item["assets"]
        .as_array()
        .context("Faltan archivos")?
        .iter()
        .find(|x| x["name"] == filename && x["state"] == "uploaded")
        .context("Falta el paquete firmado")?;
    let size = asset["size"]
        .as_u64()
        .filter(|n| (128..=LIMIT).contains(n))
        .context("Tamaño incorrecto")?;
    Ok(Some(Release {
        version: v.into(),
        size,
    }))
}

fn latest_api(current: &str) -> Result<Option<Release>> {
    let response = client(10, reqwest::redirect::Policy::none())?
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .header("Accept", "application/vnd.github+json")
        .send()?
        .error_for_status()?;
    let mut data = Vec::new();
    response.take(1024 * 1024).read_to_end(&mut data)?;
    parse(&data, current)
}

fn package_url(v: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/v{v}/Visor-{v}-x64.visor")
}

// La ruta pública de Releases sigue disponible cuando la cuota de la API está agotada.
fn latest_web(current: &str) -> Result<Option<Release>> {
    let base = format!("https://github.com/{REPO}/releases/");
    let response = client(10, reqwest::redirect::Policy::none())?
        .head(format!("{base}latest"))
        .header("Cache-Control", "no-cache")
        .send()?
        .error_for_status()?;
    ensure!(
        response.status().is_redirection(),
        "GitHub no indicó la última versión"
    );
    let location = response
        .headers()
        .get(reqwest::header::LOCATION)
        .context("Falta la etiqueta de GitHub")?
        .to_str()?;
    let tag = response.url().join(location)?;
    let v = tag
        .as_str()
        .strip_prefix(&format!("{base}tag/v"))
        .context("Etiqueta de otro repositorio")?;
    let [a, b, c] = version(v)?;
    ensure!(v == format!("{a}.{b}.{c}"), "Etiqueta incorrecta");
    if [a, b, c] <= version(current)? {
        return Ok(None);
    }
    let asset = client(12, reqwest::redirect::Policy::limited(5))?
        .head(package_url(v))
        .header("Accept-Encoding", "identity")
        .send()?
        .error_for_status()?;
    ensure!(
        asset.status() == reqwest::StatusCode::OK,
        "Paquete no disponible"
    );
    let size = asset
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|h| h.to_str().ok()?.parse::<u64>().ok())
        .filter(|n| (128..=LIMIT).contains(n))
        .context("Tamaño de actualización inválido")?;
    Ok(Some(Release {
        version: v.into(),
        size,
    }))
}
fn latest(current: &str) -> Result<Option<Release>> {
    latest_web(current)
        .or_else(|web| latest_api(current).with_context(|| format!("GitHub Releases: {web}")))
}
fn explain(error: &anyhow::Error) -> String {
    if let Some(e) = error.downcast_ref::<reqwest::Error>() {
        if e.is_timeout() {
            return "GitHub tardó demasiado en responder.".into();
        }
        if e.is_connect() {
            return "No se pudo conectar con GitHub. Revisá la red.".into();
        }
        if let Some(status) = e.status() {
            return format!(
                "GitHub respondió HTTP {}. Volvé a intentar más tarde.",
                status.as_u16()
            );
        }
    }
    "No se pudo leer la versión publicada en GitHub.".into()
}
fn fetch(release: &Release) -> Result<tempfile::TempPath> {
    let response = client(300, reqwest::redirect::Policy::limited(5))?
        .get(package_url(&release.version))
        .header("Accept-Encoding", "identity")
        .send()?
        .error_for_status()?;
    let mut file = tempfile::NamedTempFile::new()?;
    let bytes = std::io::copy(&mut response.take(release.size + 1), &mut file)?;
    ensure!(bytes == release.size, "Descarga incompleta");
    Ok(file.into_temp_path())
}

impl Updater {
    pub fn start(&mut self, bus: Bus) {
        if let Some(path) = std::env::var_os("RVISOR_INSTALLER").map(PathBuf::from)
            && path.parent() == Some(local().join("Actualizaciones").as_path())
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&format!("Visor-{VERSION}-")) && n.ends_with(".exe"))
        {
            thread::spawn(move || {
                for _ in 0..20 {
                    thread::sleep(Duration::from_millis(250));
                    if std::fs::remove_file(&path).is_ok() || !path.exists() {
                        break;
                    }
                }
            });
        }
        self.automatic = distribution().is_some();
        self.disabled = local().join("sin-actualizaciones").exists();
        if !self.disabled {
            self.search(bus, false);
        }
    }
    pub fn toggle(&mut self) {
        let path = local().join("sin-actualizaciones");
        let result = if self.disabled {
            std::fs::remove_file(path)
        } else {
            std::fs::create_dir_all(local()).and_then(|_| std::fs::write(path, b""))
        };
        if result.is_ok() {
            self.disabled = !self.disabled;
            if !self.disabled {
                self.next_search = Some(Instant::now());
            }
        } else {
            self.message = "No se pudo guardar la preferencia.".into();
        }
    }
    pub fn search(&mut self, bus: Bus, manual: bool) {
        if self.busy || self.searching {
            return;
        }
        self.searching = true;
        let interval = Duration::from_secs(4 * 3600);
        self.next_search = Some(Instant::now() + interval);
        bus.1.request_repaint_after(interval);
        if manual {
            self.message = "Buscando en GitHub…".into();
        }
        thread::spawn(move || {
            let result = latest(VERSION);
            let message = match &result {
                Ok(Some(r)) => format!("Visor {} disponible", r.version),
                Ok(None) if manual => "Ya tenés la última versión.".into(),
                Err(e) => explain(e),
                _ => String::new(),
            };
            bus.send(Event::Update(Status::Searched(result.ok(), message)));
        });
    }
    pub fn available(&self) -> Option<&str> {
        self.release.as_ref().map(|r| r.version.as_str())
    }
    pub fn download(&mut self, bus: Bus) {
        let Some(r) = &self.release else { return };
        let release = Release {
            version: r.version.clone(),
            size: r.size,
        };
        self.busy = true;
        self.message = "Descargando actualización…".into();
        thread::spawn(move || {
            let status = match fetch(&release) {
                Ok(path) => {
                    bus.send(Event::Checking);
                    match check(&path) {
                        Ok((_, v)) if v == release.version => Status::Downloaded(path, v),
                        _ => Status::Error("Firma o versión incorrecta.".into()),
                    }
                }
                Err(_) => Status::Error("No se pudo descargar. Volvé a intentar.".into()),
            };
            bus.send(Event::Update(status));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_only() -> Result<()> {
        let mut item = serde_json::json!({"draft":false,"prerelease":false,"tag_name":"v1.11.0","assets":[{"name":"Visor-1.11.0-x64.visor","state":"uploaded","size":5000}]});
        let read = |x: &serde_json::Value, v: &str| parse(x.to_string().as_bytes(), v);
        assert_eq!(read(&item, "1.9.9")?.unwrap().version, "1.11.0");
        assert!(read(&item, "1.11.0")?.is_none());
        assert!(read(&item, "2.0.0")?.is_none());
        for key in ["prerelease", "draft"] {
            item[key] = true.into();
            assert!(read(&item, "1.0.0").is_err());
            item[key] = false.into();
        }
        item["assets"][0]["size"] = (LIMIT + 1).into();
        assert!(read(&item, "1.0.0").is_err());
        item["assets"] = serde_json::json!([]);
        assert!(read(&item, "1.0.0").is_err());
        Ok(())
    }
    #[test]
    #[ignore = "Necesita la versión publicada en GitHub"]
    fn published() -> Result<()> {
        let release = latest_web("1.10.1")?.context("Falta release")?;
        println!(
            "GitHub Releases v{} · {} bytes",
            release.version, release.size
        );
        let path = fetch(&release)?;
        assert_eq!(check_for(&path, "1.10.1")?.1, release.version);
        assert!(latest(&release.version)?.is_none());
        Ok(())
    }
}
