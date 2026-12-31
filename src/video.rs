use super::*;
use libmpv2::{Mpv, events::Event as MpvEvent};
use std::{sync::Arc, time::Duration};

pub enum Action {
    SetVolume(i32),
    Load(Option<PathBuf>, u64),
    Pause,
    Seek(f64, bool),
    Volume(i32),
    Mute,
    Rotate,
    Speed(f64),
    Repeat(bool),
    Flip(bool),
    Capture(PathBuf, bool),
    View(f64, f64, f64, bool),
    Quit,
}
#[derive(Default, Clone, PartialEq)]
pub struct State {
    pub margins: [u32; 6],
    pub fps: f64,
    pub display: [u32; 2],
    pub size: [u32; 2],
    pub time: f64,
    pub duration: f64,
    pub volume: i32,
    pub paused: bool,
    pub mute: bool,
}
pub struct Player {
    loader: render::Loader,
    bus: Bus,
    rx: Option<Receiver<Action>>,
    starting: bool,
    tx: Sender<Action>,
    worker: Option<thread::JoinHandle<()>>,
    pub state: State,

    thumb: Option<u64>,
    fit: f32,
    zoom: f32,
    pan: Vec2,
    actual: bool,
}
fn run(m: Arc<Mpv>, bus: Bus, rx: Receiver<Action>) {
    let dir = local();
    let _ = std::fs::create_dir_all(&dir);
    let settings = dir.join("volumen.txt");
    let mut volume = std::fs::read_to_string(&settings)
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(75)
        .clamp(0, 100);
    let _ = m.set_property("volume", volume as f64);
    let mut id = 0;
    let mut active = false;
    let mut first = false;
    let mut rotation = 0i64;
    let mut last = Instant::now();
    let mut prev = State::default();
    loop {
        let action = if active {
            match rx.recv_timeout(Duration::from_millis(30)) {
                Ok(a) => Some(a),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => break,
            }
        } else {
            rx.recv().ok()
        };
        match action {
            Some(Action::Quit) => break,
            Some(Action::Load(path, n)) => {
                id = n;
                rotation = 0;
                let _ = m.set_property("speed", 1.0f64);
                let _ = m.set_property("loop-file", "no");
                let _ = m.set_property("vf", "");
                active = path.is_some();
                first = active;
                prev = State::default();
                if let Some(p) = path {
                    let _ = m.set_property("video-rotate", 0i64);
                    let _ = m.set_property("pause", "no");
                    if m.command("loadfile", &[&p.to_string_lossy(), "replace"])
                        .is_err()
                    {
                        bus.send(Event::Video(id, Err("No se pudo abrir el video".into())));
                        active = false;
                    }
                } else {
                    let _ = m.command("stop", &[]);
                }
            }
            Some(Action::Pause) => {
                if m.get_property::<String>("eof-reached")
                    .is_ok_and(|v| v == "yes")
                {
                    let _ = m.command("seek", &["0", "absolute"]);
                    let _ = m.set_property("pause", "no");
                } else {
                    let _ = m.command("cycle", &["pause"]);
                }
            }
            Some(Action::Seek(x, abs)) => {
                let _ = m.command(
                    "seek",
                    &[
                        &x.to_string(),
                        if abs {
                            "absolute+exact"
                        } else {
                            "relative+exact"
                        },
                    ],
                );
            }
            Some(a @ (Action::Volume(_) | Action::SetVolume(_))) => {
                volume = match a {
                    Action::Volume(v) => volume + v,
                    Action::SetVolume(v) => v,
                    _ => volume,
                }
                .clamp(0, 100);
                let _ = m.set_property("volume", volume as f64);
                let _ = m.set_property("mute", "no");
                let _ = std::fs::write(&settings, volume.to_string());
            }
            Some(Action::Mute) => {
                let _ = m.command("cycle", &["mute"]);
            }
            Some(Action::View(z, x, y, actual)) => {
                let _ = m.set_property("video-unscaled", if actual { "yes" } else { "no" });
                let _ = m.set_property("video-zoom", z);
                let _ = m.set_property("video-pan-x", x);
                let _ = m.set_property("video-pan-y", y);
            }
            Some(Action::Speed(v)) => {
                let _ = m.set_property("speed", v);
            }
            Some(Action::Repeat(on)) => {
                let _ = m.set_property("loop-file", if on { "inf" } else { "no" });
            }
            Some(Action::Flip(on)) => {
                let _ = m.set_property("vf", if on { "hflip" } else { "" });
            }
            Some(Action::Capture(path, copy)) => {
                let result = m.command("screenshot-to-file", &[&path.to_string_lossy(), "video"]);
                if result.is_err() {
                    bus.send(Event::Notice("No se pudo capturar el fotograma".into()));
                } else if copy {
                    hud::copy_image(&path, &bus);
                    let _ = std::fs::remove_file(path);
                } else {
                    bus.send(Event::Notice("Fotograma guardado".into()));
                }
            }
            Some(Action::Rotate) => {
                rotation = (rotation + 90) % 360;
                let _ = m.set_property("video-rotate", rotation);
            }
            None if !active => break,
            None => {}
        }
        while let Some(event) = m.wait_event(0.0) {
            match event {
                Ok(MpvEvent::PlaybackRestart) if active && first => {
                    first = false;
                    let prop = |k| m.get_property::<String>(k).unwrap_or_default();
                    bus.send(Event::Video(
                        id,
                        Ok(format!(
                            "{} {} audio={}",
                            prop("hwdec-current"),
                            prop("video-format"),
                            prop("current-ao")
                        )),
                    ));
                }
                Err(_) if active => {
                    bus.send(Event::Video(id, Err("Video dañado o incompatible".into())));
                    active = false;
                }
                Ok(MpvEvent::Shutdown) => return,
                _ => {}
            }
        }
        if active && !first && last.elapsed() >= Duration::from_millis(100) {
            last = Instant::now();
            let yes = |k| m.get_property::<String>(k).is_ok_and(|s| s == "yes");
            let val = |k| m.get_property::<f64>(k).unwrap_or_default().max(0.);
            let mut display = [val("dwidth") as u32, val("dheight") as u32];
            if (val("video-params/rotate") as i64).rem_euclid(180) == 90 {
                display.swap(0, 1);
            }
            let state = State {
                margins: [
                    "osd-dimensions/w",
                    "osd-dimensions/h",
                    "osd-dimensions/ml",
                    "osd-dimensions/mr",
                    "osd-dimensions/mt",
                    "osd-dimensions/mb",
                ]
                .map(|key| val(key) as u32),
                fps: val("container-fps"),
                display,
                size: [val("width") as u32, val("height") as u32],
                paused: yes("pause"),
                mute: yes("mute"),
                time: val("time-pos"),
                duration: val("duration"),
                volume,
            };
            if state != prev {
                prev = state.clone();
                bus.send(Event::State(id, state));
            }
        }
    }
}
impl Player {
    pub fn new(cc: &eframe::CreationContext<'_>, bus: Bus) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        Ok(Self {
            tx,
            worker: None,
            loader: cc.get_proc_address.clone().context("Falta OpenGL")?,
            bus,
            rx: Some(rx),
            starting: false,
            state: State::default(),

            thumb: None,
            fit: 1.,
            zoom: 1.,
            pan: Vec2::ZERO,
            actual: false,
        })
    }
    fn init() -> Result<Arc<Mpv>> {
        // Cargar desde la carpeta del ejecutable y mantener el módulo durante el proceso.
        // Evita buscar en el directorio del medio y permite informar si falta una DLL.
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::System::LibraryLoader::*;
        let dll = std::env::current_exe()?.with_file_name("libmpv-2.dll");
        let path = dll.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        let module = unsafe {
            LoadLibraryExW(
                path.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if module.is_null() {
            return Err(std::io::Error::last_os_error()).context("No se pudo cargar libmpv-2.dll");
        }
        let mpv = Arc::new(Mpv::with_initializer(|m| {
            for (k, v) in [
                ("config", "no"),
                ("load-scripts", "no"),
                ("access-references", "no"),
                ("sub-auto", "no"),
                ("audio-file-auto", "no"),
                ("ytdl", "no"),
                ("hwdec", "auto-safe"),
                ("keep-open", "yes"),
                ("vo", "libmpv"),
                ("osd-level", "0"),
                ("demuxer-lavf-o", "protocol_whitelist=file"),
            ] {
                m.set_option(k, v)?;
            }
            Ok(())
        })?);
        Ok(mpv)
    }
    pub fn attach(&mut self, result: Result<Arc<Mpv>>) -> Result<()> {
        self.starting = false;
        let mpv = result?;
        render::start(self.loader.clone(), self.bus.1.clone(), mpv.clone())?;
        let bus = self.bus.clone();
        let rx = self.rx.take().context("Reproductor ya iniciado")?;
        self.worker = Some(
            thread::Builder::new()
                .name("mpv".into())
                .spawn(move || run(mpv, bus, rx))?,
        );
        Ok(())
    }
    pub fn sender(&self) -> Sender<Action> {
        self.tx.clone()
    }
    pub fn send(&self, a: Action) {
        let _ = self.tx.send(a);
    }
    pub fn open(&mut self, p: Option<&PathBuf>, id: u64) {
        self.thumb = p.map(|_| id);
        self.fit = 1.;
        self.state = State::default();
        if !self.starting && self.worker.is_none() {
            if p.is_none() {
                return;
            }
            self.starting = true;
            let bus = self.bus.clone();
            thread::spawn(move || bus.send(Event::Ready(Self::init())));
        }
        self.send(Action::Load(p.cloned(), id));
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.actual = false;
        if p.is_some() {
            self.send(Action::View(0., 0., 0., false));
        }
    }
    pub fn update(&mut self, s: State) {
        self.state = s;
    }
    pub fn zoom_by(&mut self, f: f32, rect: egui::Rect) {
        if f == 0. {
            self.zoom = 1.;
            self.pan = Vec2::ZERO;
            self.actual = false;
        } else {
            self.zoom = (self.zoom * f).clamp(0.25, 16.);
        }
        self.apply_view(rect);
    }
    fn apply_view(&self, rect: egui::Rect) {
        let zoom = if self.actual {
            self.zoom
        } else {
            self.zoom * self.fit
        };
        let pan = self.pan / rect.size() / zoom;
        self.send(Action::View(
            zoom.log2().into(),
            pan.x.into(),
            pan.y.into(),
            self.actual,
        ));
    }
    pub fn percent(&self) -> f32 {
        self.zoom * 100.
    }
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        opts: crate::settings::Options,
        blocked: bool,
        full: bool,
        bg: egui::Color32,
    ) {
        let rect = ui.max_rect();
        let [w, h] = self.state.display;
        let thumb = if w > 0 && h > 0 && self.state.time > 0.04 {
            self.thumb.take().map(|id| (id, self.bus.clone()))
        } else {
            None
        };
        render::paint(
            ui,
            thumb,
            (bg.a() < 255).then_some((self.state.margins, bg)),
        );
        if w > 0 && h > 0 {
            let size = Vec2::new(w as f32, h as f32);
            let frame = size * (rect.size() / size).min_elem();
            let available = hud::stage(rect, full).size();
            let scale = (available / frame).min_elem();
            if (self.fit - scale).abs() > 0.0001 {
                self.fit = scale;
                self.apply_view(rect);
            }
            if !full && self.zoom == 1. && !self.actual && self.pan == Vec2::ZERO {
                hud::mask(
                    ui,
                    egui::Rect::from_center_size(rect.center(), frame * scale),
                    bg,
                );
            }
        }
        if blocked {
            return;
        }
        let key = |k| ui.input(|i| i.key_pressed(k));
        let ctrl = ui.input(|i| i.modifiers.ctrl);
        let rect = ui.max_rect();
        let scroll = ui.input(|i| i.smooth_scroll_delta().y);
        let mut changed = false;
        if key(Key::Num0) || key(Key::Num1) {
            self.zoom = 1.;
            self.pan = Vec2::ZERO;
            self.actual = key(Key::Num1);
            changed = true;
        }
        if scroll != 0.
            && let Some(pos) = ui.input(|i| i.pointer.hover_pos())
        {
            let z = (self.zoom * (scroll * opts.speed()).exp()).clamp(0.25, 16.);
            self.pan += (pos - rect.center() - self.pan) * (1. - z / self.zoom);
            self.zoom = z;
            changed = true;
        }
        if ui.input(|i| {
            i.pointer.primary_down() && i.pointer.press_origin().is_some_and(|p| !hud::hit(rect, p))
        }) {
            self.pan += ui.input(|i| i.pointer.delta());
            changed = true;
        }
        if changed {
            self.apply_view(rect);
        }
        if key(Key::Space) {
            self.send(Action::Pause)
        }
        if key(Key::ArrowRight) && ctrl {
            self.send(Action::Seek(opts.seek(), false))
        }
        if key(Key::ArrowLeft) && ctrl {
            self.send(Action::Seek(-opts.seek(), false))
        }
        if key(Key::ArrowUp) {
            self.send(Action::Volume(opts.volume()))
        }
        if key(Key::ArrowDown) {
            self.send(Action::Volume(-opts.volume()))
        }
        if key(Key::M) {
            self.send(Action::Mute)
        }
        if key(Key::R) {
            self.send(Action::Rotate)
        }
    }
    pub fn shutdown(&mut self) {
        self.send(Action::Quit);
        render::stop();
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mp4_corrupto_devuelve_error() -> Result<()> {
        let path =
            std::env::temp_dir().join(format!("visor-archivo dañado-{}.mp4", std::process::id()));
        let mut file = std::fs::File::create_new(&path)?;
        struct Temp(std::path::PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let temp = Temp(path);
        std::io::Write::write_all(&mut file, b"\x00\x00\x00\x18ftypmp42")?;
        drop(file);
        let mpv = Mpv::with_initializer(|m| {
            m.set_option("config", "no")?;
            m.set_option("vo", "null")?;
            m.set_option("ao", "null")
        })?;
        mpv.command(
            "loadfile",
            &[temp.0.to_str().context("Ruta temporal inválida")?],
        )?;
        let start = Instant::now();
        while start.elapsed().as_secs() < 5 {
            if let Some(Err(libmpv2::Error::Raw(code))) = mpv.wait_event(0.1) {
                assert_eq!(code, libmpv2::mpv_error::UnknownFormat);
                return Ok(());
            }
        }
        anyhow::bail!("Falta el evento de error")
    }
}
