//! Pruebas de la ventana real en un perfil temporal. Nunca cerrar procesos ajenos.
use super::*;
use std::{
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    process::Child,
    ptr::null_mut,
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{ProcessStatus::*, Threading::OpenMutexW},
    UI::{HiDpi::*, WindowsAndMessaging::*},
};
type Rgb = [u8; 3];
fn pause(ms: u64) {
    sleep(Duration::from_millis(ms));
}
struct Window {
    child: Child,
    h: HWND,
    start: Instant,
}
unsafe extern "system" fn find(h: HWND, p: isize) -> i32 {
    unsafe {
        let w = &mut *(p as *mut Window);
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if pid == w.child.id() && IsWindowVisible(h) != 0 && GetWindowTextLengthW(h) > 0 {
            w.h = h;
            return 0;
        }
        1
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        if !self.h.is_null() && self.child.try_wait().is_ok_and(|s| s.is_none()) {
            unsafe {
                PostMessageW(self.h, WM_CLOSE, 0, 0);
            }
        }
        for _ in 0..100 {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            pause(40);
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Window {
    fn open(exe: &Path, profile: &Path, file: Option<&Path>, mode: Option<&str>) -> Result<Self> {
        let mut c = Command::new(exe);
        c.env("LOCALAPPDATA", profile)
            .env("RVISOR_BENCH_SESSION", std::process::id().to_string())
            .arg("--benchmark")
            .stdout(std::process::Stdio::null());
        if let Some(m) = mode {
            c.arg(format!("--{m}"));
        }
        if let Some(f) = file {
            c.arg(f);
        }
        let start = Instant::now();
        let mut w = Self {
            child: c.spawn().with_context(|| exe.display().to_string())?,
            h: null_mut(),
            start,
        };
        while w.h.is_null() {
            ensure!(
                start.elapsed().as_secs() < 8 && w.child.try_wait()?.is_none(),
                "No apareció la ventana de {}",
                exe.display()
            );
            unsafe {
                EnumWindows(Some(find), std::ptr::from_mut(&mut w) as isize);
            }
            pause(3);
        }
        Ok(w)
    }
    fn key(&self, k: u32) {
        unsafe {
            let code = ((windows_sys::Win32::UI::Input::KeyboardAndMouse::MapVirtualKeyW(k, 0)
                << 16)
                | 1) as isize;
            PostMessageW(self.h, WM_KEYDOWN, k as usize, code);
            PostMessageW(self.h, WM_KEYUP, k as usize, code | 0xc0000000);
        }
    }
    fn size(&self) -> (i32, i32) {
        let mut r = RECT::default();
        unsafe {
            GetClientRect(self.h, &mut r);
        }
        (r.right, r.bottom)
    }
    fn pixel(&self, x: f32, y: f32) -> Rgb {
        let (w, h) = self.size();
        unsafe {
            let dc = GetDC(self.h);
            let c = GetPixel(dc, (x * w as f32) as i32, (y * h as f32) as i32);
            ReleaseDC(self.h, dc);
            [c as u8, (c >> 8) as u8, (c >> 16) as u8]
        }
    }
    fn wait(&self, from: Instant, mut check: impl FnMut() -> bool) -> Result<u128> {
        while !check() {
            ensure!(
                from.elapsed().as_secs() < 7 && unsafe { IsWindow(self.h) } != 0,
                "Tiempo agotado. Centro {:?}, tamaño {:?}",
                self.pixel(0.5, 0.5),
                self.size()
            );
            pause(4);
        }
        Ok(from.elapsed().as_millis())
    }
    fn at(&self, from: Instant, x: f32, y: f32, color: Rgb) -> Result<u128> {
        self.wait(from, || {
            self.pixel(x, y)
                .iter()
                .zip(color)
                .all(|(a, b)| a.abs_diff(b) < 20)
        })
    }
    fn center(&self, from: Instant, c: Rgb) -> Result<u128> {
        self.at(from, 0.5, 0.5, c)
    }
    fn memory(&self) -> Result<[usize; 3]> {
        let mut m = PROCESS_MEMORY_COUNTERS::default();
        m.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        ensure!(
            unsafe {
                K32GetProcessMemoryInfo(
                    self.child.as_raw_handle(),
                    &mut m,
                    size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                )
            } != 0
        );
        Ok([m.WorkingSetSize, m.PagefileUsage, m.PeakWorkingSetSize].map(|n| n / 1048576))
    }
    fn shot(&self, name: &str) -> Result<()> {
        let (w, h) = self.size();
        ensure!(w > 0 && h > 0);
        let mut data = vec![0u8; (w * h * 4) as usize];
        unsafe {
            let dc = GetDC(self.h);
            let mem = CreateCompatibleDC(dc);
            let bmp = CreateCompatibleBitmap(dc, w, h);
            let old = SelectObject(mem, bmp);
            let ok = BitBlt(mem, 0, 0, w, h, dc, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            let mut info = BITMAPINFO::default();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            };
            let rows = GetDIBits(
                dc,
                bmp,
                0,
                h as u32,
                data.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            );
            DeleteObject(bmp);
            DeleteDC(mem);
            ReleaseDC(self.h, dc);
            ensure!(ok != 0 && rows == h, "Captura fallida");
        }
        for px in data.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        image::save_buffer(
            format!("target/{name}.png"),
            &data,
            w as u32,
            h as u32,
            image::ColorType::Rgba8,
        )?;
        Ok(())
    }
}
fn jpeg(p: &Path, c: Rgb, large: bool) -> Result<()> {
    let mut im = image::RgbImage::from_pixel(4000, 3000, image::Rgb(c));
    if large {
        for y in 1350..1650 {
            for x in 2140..2220 {
                im.put_pixel(x, y, image::Rgb([20, 40, 220]));
            }
            for x in 2230..2250 {
                im.put_pixel(x, y, image::Rgb([if x == 2240 { 255 } else { 0 }; 3]));
            }
        }
    }
    image::codecs::jpeg::JpegEncoder::new_with_quality(File::create(p)?, 97).encode_image(&im)?;
    Ok(())
}
fn animation(path: &Path, c: Rgb, gif: bool) -> Result<()> {
    let frames = [c, [10, 60, 180]].map(|rgb| {
        image::RgbaImage::from_pixel(360, 240, image::Rgba([rgb[0], rgb[1], rgb[2], 255]))
    });
    if gif {
        let mut enc = image::codecs::gif::GifEncoder::new(File::create(path)?);
        enc.set_repeat(image::codecs::gif::Repeat::Infinite)?;
        for f in frames {
            enc.encode_frame(image::Frame::from_parts(
                f,
                0,
                0,
                image::Delay::from_numer_denom_ms(200, 1),
            ))?;
        }
    } else {
        fn chunk(buf: &mut Vec<u8>, tag: &[u8], data: &[u8]) {
            buf.extend(tag);
            buf.extend((data.len() as u32).to_le_bytes());
            buf.extend(data);
            if data.len() % 2 == 1 {
                buf.push(0);
            }
        }
        let mut body = b"WEBP".to_vec();
        chunk(&mut body, b"VP8X", &[2, 0, 0, 0, 103, 1, 0, 239, 0, 0]);
        chunk(&mut body, b"ANIM", &[0; 6]);
        for frame in frames {
            let mut out = std::io::Cursor::new(Vec::new());
            frame.write_to(&mut out, image::ImageFormat::WebP)?;
            let mut data = vec![0, 0, 0, 0, 0, 0, 103, 1, 0, 239, 0, 0, 200, 0, 0, 2];
            data.extend(&out.into_inner()[12..]);
            chunk(&mut body, b"ANMF", &data);
        }
        let mut data = vec![];
        chunk(&mut data, b"RIFF", &body);
        fs::write(path, data)?;
    }
    Ok(())
}
fn photos(dir: &Path) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(dir)?;
    let mut files = vec![];
    for (i, ext) in ["jpg", "jpg", "png", "bmp", "tiff", "gif", "webp", "jpg"]
        .into_iter()
        .enumerate()
    {
        let p = dir.join(format!("niño {}.{ext}", if i == 7 { 10 } else { i + 1 }));
        let c = [25 * (i + 1) as u8, 120, 60];
        match ext {
            "gif" | "webp" => animation(&p, c, ext == "gif")?,
            _ if i < 2 => jpeg(&p, c, false)?,
            _ => image::RgbImage::from_pixel(360, 240, image::Rgb(c)).save(&p)?,
        }
        files.push(p);
    }
    fs::write(dir.join("niño 9.jpg"), "invalid")?;
    Ok(files)
}
fn send(exe: &Path, profile: &Path, p: &Path) -> Result<()> {
    let mut child = Command::new(exe)
        .env("LOCALAPPDATA", profile)
        .env("RVISOR_BENCH_SESSION", std::process::id().to_string())
        .arg("--benchmark")
        .arg(p)
        .spawn()?;
    for _ in 0..120 {
        if let Some(exit) = child.try_wait()? {
            ensure!(exit.success());
            return Ok(());
        }
        pause(40);
    }
    child.kill()?;
    child.wait()?;
    bail!("No hubo respuesta de la instancia")
}
fn independent(path: &Path, data: &[u8]) -> Result<()> {
    use windows_sys::Win32::Storage::FileSystem::*;
    let n = data.len().next_multiple_of(4096);
    let mut bytes = vec![0; n + 4096];
    let offset = bytes.as_ptr().align_offset(4096);
    let aligned = &mut bytes[offset..offset + n];
    aligned[..data.len()].copy_from_slice(data);
    let mut f = File::options()
        .create_new(true)
        .write(true)
        .custom_flags(FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH)
        .open(path)?;
    f.write_all(aligned)?;
    f.set_len(data.len() as u64)?;
    Ok(())
}
fn measure(mode: &str, exes: &[PathBuf], root: &Path) -> Result<()> {
    let d = root.join("fotos");
    fs::create_dir_all(&d)?;
    for i in 1..=9 {
        jpeg(&d.join(format!("{i}.jpg")), [22 * i, 80, 42], true)?;
    }
    let file = d.join("3.jpg");
    let mut rows = vec![vec![]; exes.len()];
    let runs = match mode {
        "frio" => 10,
        "apertura" => 13,
        _ => 1,
    };
    for i in 0..runs {
        for j in 0..exes.len() {
            let idx = if i % 2 == 0 { j } else { exes.len() - 1 - j };
            let exe = &exes[idx];
            let tmp = tempfile::tempdir_in(root)?;
            let w = if mode == "frio" {
                let copy = tmp.path().join("visor.exe");
                let photo = tmp.path().join("3.jpg");
                independent(&copy, &fs::read(exe)?)?;
                independent(&photo, &fs::read(&file)?)?;
                Window::open(&copy, tmp.path(), Some(&photo), None)?
            } else {
                Window::open(exe, tmp.path(), Some(&file), None)?
            };
            let ms = w.center(w.start, [66, 80, 42])?;
            if i > 0 || mode != "apertura" {
                rows[idx].push(ms);
            }
            if mode == "frio" {
                w.key(49);
                let mut changes = 0;
                let zoom = w.wait(w.start, || {
                    if w.pixel(0.5, 0.5)[0].abs_diff(66) > 12 {
                        changes += 1;
                    }
                    w.pixel(0.6875, 0.5)[2] > 185
                })?;
                println!("{} {ms} ms zoom {zoom} ms cambios {changes}", exe.display());
            }
            if mode == "memoria" {
                pause(1200);
                println!(
                    "{} inicio {ms} ms memoria {:?} MiB",
                    exe.display(),
                    w.memory()?
                );
                for rapid in [false, true] {
                    let mut current = 3;
                    for k in [4, 5, 6, 7, 6, 5, 4, 3] {
                        let t = Instant::now();
                        w.key(if k > current { 39 } else { 37 });
                        current = k;
                        let elapsed = w.center(t, [22 * k, 80, 42])?;
                        if !rapid {
                            pause(650);
                        }
                        let initial = w.memory()?;
                        let t = Instant::now();
                        w.key(49);
                        let zoom = w.at(t, 0.6875, 0.5, [20, 40, 220])?;
                        if !rapid {
                            w.wait(t, || w.pixel(0.75, 0.5)[0] > 215)?;
                        }
                        println!(
                            "foto {k} {elapsed} ms zoom {zoom} ms detalle {} ms {:?} → {:?} MiB",
                            t.elapsed().as_millis(),
                            initial,
                            w.memory()?
                        );
                    }
                }
                w.key(48);
                pause(800);
                w.at(Instant::now(), 0.6875, 0.5, [66, 80, 42])?;
            }
            drop(w);
            pause(120);
        }
    }
    for (exe, mut row) in exes.iter().zip(rows) {
        let original = row.clone();
        row.sort_unstable();
        let n = row.len();
        println!(
            "{}",
            serde_json::json!({"exe":exe,"ms":original,"mediana":(row[n/2]+row[(n-1)/2])as f64/2.,"objetivo":row.iter().filter(|&&ms|ms<=230).count()})
        );
    }
    Ok(())
}

fn prototype(profile: &Path, modes: &[String]) -> Result<()> {
    let file = Path::new("prototipo/vendor/prueba ñ.mp4").canonicalize()?;
    let exe = Path::new("prototipo/target/release/visor.exe");
    let defaults = ["gl", "wid", "wid", "gl"].repeat(3);
    let modes: Vec<_> = if modes.is_empty() {
        defaults
    } else {
        modes.iter().map(|s| s.as_str()).collect()
    };
    for mode in modes {
        ensure!(matches!(mode, "gl" | "wid"));
        let w = Window::open(exe, profile, Some(&file), Some(mode))?;
        let elapsed = w.at(w.start, 0.25, 0.5, [18, 223, 175])?;
        pause(350);
        let [r, g, b] = w.pixel(0.595, 0.5);
        let overlay = b > 145 && r > 65 && g < 100 && b > r;
        let mut times = Vec::new();
        for (width, height) in [(640, 480), (960, 540), (720, 405)] {
            let mut outer = RECT::default();
            unsafe {
                GetWindowRect(w.h, &mut outer);
            }
            let (x, y) = w.size();
            let t = Instant::now();
            unsafe {
                SetWindowPos(
                    w.h,
                    null_mut(),
                    120,
                    120,
                    width + outer.right - outer.left - x,
                    height + outer.bottom - outer.top - y,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
            pause(40);
            times.push(w.wait(t, || {
                w.size() == (width, height)
                    && w.pixel(0.25, 0.5)[1] > 200
                    && w.pixel(0.98, 0.5)[1] > 200
                    && (height != 480 || w.pixel(0.5, 0.03).iter().all(|&c| c < 30))
            })?);
        }
        println!("{mode} {elapsed} ms superposición {overlay} tamaños {times:?}");
    }
    Ok(())
}
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let handle = OpenMutexW(0x100000, 0, windows_sys::w!(r"Local\VisorRust.4257B1F0"));
        if !handle.is_null() {
            CloseHandle(handle);
            if args.get(1).is_some_and(|p| p != "target/release/visor.exe")
                && args.first().is_some_and(|s| s != "prototipo")
            {
                bail!("Cerrá el visor antes de probar versiones anteriores");
            }
        }
    }
    let mode = args.first().map_or("fotos", String::as_str);
    let tmp = tempfile::tempdir()?;
    let profile = tmp.path();
    let prefs = profile.join("VisorRust");
    fs::create_dir_all(&prefs)?;
    let exes = if args.len() > 1 {
        args[1..].iter().map(PathBuf::from).collect::<Vec<_>>()
    } else {
        vec!["target/release/visor.exe".into()]
    };
    let exe = &exes[0];
    let video = Path::new("vendor/videos/test.mp4");
    let green = [18, 223, 175];
    match mode {
        "apertura" | "frio" | "memoria" => measure(mode, &exes, profile)?,
        "prototipo" => prototype(profile, &args[1..])?,
        "nuevos" => {
            for name in ["fixture.avif", "fixture.jxl", "preview.dng", "full.dng"] {
                let path = Path::new("tests/muestras").join(name).canonicalize()?;
                let w = Window::open(exe, profile, Some(&path), None)?;
                let t = if name.ends_with("dng") {
                    w.wait(w.start, || *w.pixel(0.5, 0.5).iter().max().unwrap() > 60)?
                } else {
                    w.center(w.start, [48, 160, 128])?
                };
                println!("{name} {t} ms");
                pause(300);
                w.shot(name)?;
            }
        }
        "rutas" => {
            let dir = profile
                .join("á".repeat(100))
                .join("z".repeat(99))
                .join("ñ".repeat(45));
            fs::create_dir_all(&dir)?;
            let p = dir.join("foto de prueba.jpg");
            let mut jpg = std::io::Cursor::new(Vec::new());
            image::RgbImage::from_pixel(320, 180, image::Rgb([221, 52, 75]))
                .write_to(&mut jpg, image::ImageFormat::Jpeg)?;
            let mut data = jpg.into_inner();
            data.splice(2..2,b"\xff\xe1\x00\x22Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".iter().copied());
            fs::write(&p, data)?;
            let w = Window::open(exe, profile, Some(&p), None)?;
            w.center(w.start, [221, 52, 75])?;
            pause(400);
            ensure!(
                w.pixel(0.5, 0.70)[0] > 200 && w.pixel(0.64, 0.5)[0] < 50,
                "EXIF"
            );
            w.key(82);
            pause(300);
            ensure!(
                w.pixel(0.5, 0.70)[0] < 50 && w.pixel(0.64, 0.5)[0] > 200,
                "Rotación"
            );
        }
        "formatos" | "video" => {
            let exts = if mode == "video" {
                &["mp4"][..]
            } else {
                &["mp4", "avi", "mkv", "mov", "webm"][..]
            };
            for ext in exts {
                let path = video.with_extension(ext).canonicalize()?;
                let w = Window::open(exe, profile, Some(&path), None)?;
                println!("{ext} {} ms", w.at(w.start, 0.38, 0.5, green)?);
                if mode == "video" {
                    pause(300);
                    w.key(32);
                    pause(300);
                    w.shot("pausa")?;
                    pause(2300);
                    w.shot("oculto")?;
                    w.key(32);
                    pause(200);
                    w.key(38);
                    pause(300);
                    w.key(40);
                    pause(300);
                }
            }
        }
        "hud" | "temas" | "glass" => {
            let files = photos(&profile.join("fotos"))?;
            let path = if args.len() > 2 {
                PathBuf::from(&args[2]).canonicalize()?
            } else {
                files[0].clone()
            };
            for theme in if mode == "temas" {
                &["Negro", "Blanco", "Rosa", "Liquid Glass"][..]
            } else if mode == "glass" {
                &["Liquid Glass"][..]
            } else {
                &["Negro"][..]
            } {
                fs::write(prefs.join("tema-ui.txt"), theme)?;
                let w = Window::open(exe, profile, None, None)?;
                pause(700);
                w.shot(&format!("inicio-{theme}"))?;
                send(exe, profile, &path)?;
                pause(800);
                w.shot(&format!("hud-{theme}"))?;
                w.key(73);
                pause(350);
                w.shot(&format!("datos-{theme}"))?;
                w.key(73);
                pause(250);
                w.key(82);
                pause(250);
                w.shot(&format!("rotada-{theme}"))?;
                w.key(72);
                pause(250);
                w.key(72);
                pause(350);
                ensure!(w.pixel(0.01, 0.01) != [0, 0, 0], "HUD oculto");
            }
        }
        "instancia" | "alternar" | "fotos" => {
            let files = photos(&profile.join("fotos"))?;
            let w = Window::open(
                exe,
                profile,
                if mode == "instancia" {
                    None
                } else {
                    Some(&files[0])
                },
                None,
            )?;
            if mode == "alternar" {
                w.center(w.start, [25, 120, 60])?;
                for _ in 0..3 {
                    for (path, x, c) in [
                        (video.canonicalize()?, 0.38, green),
                        (files[1].clone(), 0.5, [50, 120, 60]),
                    ] {
                        let start = Instant::now();
                        send(exe, profile, &path)?;
                        println!("{} {} ms", path.display(), w.at(start, x, 0.5, c)?);
                        pause(250);
                    }
                }
            } else {
                for (i, p) in files
                    .iter()
                    .take(if mode == "instancia" { 3 } else { 8 })
                    .enumerate()
                {
                    let t = Instant::now();
                    if mode == "instancia" {
                        send(exe, profile, p)?;
                    } else if i > 0 {
                        w.key(39);
                        if i == 7 {
                            pause(400);
                            w.key(39);
                        }
                    }
                    println!(
                        "{} {} ms",
                        p.display(),
                        w.center(t, [25 * (i + 1) as u8, 120, 60])?
                    );
                    if i == 5 || i == 6 {
                        w.center(Instant::now(), [10, 60, 180])?;
                    }
                    pause(350);
                }
                if mode == "instancia" {
                    let before = w.size();
                    w.key(70);
                    pause(500);
                    ensure!(before != w.size());
                    w.key(27);
                    pause(500);
                    ensure!(before == w.size());
                }
            }
        }
        _ => bail!(
            "Pruebas: fotos, nuevos, rutas, formatos, video, instancia, alternar, apertura, frio, memoria, temas, hud, glass, prototipo"
        ),
    }
    Ok(())
}
