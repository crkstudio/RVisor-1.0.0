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
    Speed(f64),
    Repeat(bool),
    Flip(bool),
    Capture(PathBuf, bool),
    Quit,
}
#[derive(Default, Clone, PartialEq)]
pub struct State {
    pub rotation: u32,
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
    render: Option<render::Render>,
    bus: Bus,
    rx: Option<Receiver<Action>>,
    starting: bool,
    tx: Sender<Action>,
    worker: Option<thread::JoinHandle<()>>,
    pub state: State,

    request: u64,
    thumb: Option<u64>,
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
    let mut last = Instant::now();
    let mut last_action = last;
    let mut saved_volume = volume;
    let mut prev = State::default();
    'player: loop {
        let idle = prev.paused && last_action.elapsed() >= Duration::from_millis(300);
        let action = if active {
            let wait = if first {
                Duration::from_millis(4)
            } else if idle {
                Duration::from_secs(1)
            } else {
                Duration::from_millis(100).saturating_sub(last.elapsed())
            };
            match rx.recv_timeout(wait) {
                Ok(a) => Some(a),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => break,
            }
        } else {
            rx.recv().ok()
        };
        if action.is_some() {
            last_action = Instant::now();
        }
        match action {
            Some(Action::Quit) => break,
            Some(Action::Load(path, n)) => {
                id = n;
                let _ = m.set_property("speed", 1.0f64);
                let _ = m.set_property("loop-file", "no");
                let _ = m.set_property("vf", "");
                active = path.is_some();
                first = active;
                prev = State::default();
                if let Some(p) = path {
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
            }
            Some(Action::Mute) => {
                let _ = m.command("cycle", &["mute"]);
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
            None if !active => break,
            None => {}
        }
        let mut configured = false;
        while let Some(event) = m.wait_event(0.0) {
            match event {
                Ok(MpvEvent::VideoReconfig) if active && first => configured = true,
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
                Ok(MpvEvent::Shutdown) => break 'player,
                _ => {}
            }
        }
        if saved_volume != volume
            && (!active || last_action.elapsed() >= Duration::from_millis(200))
            && std::fs::write(&settings, volume.to_string()).is_ok()
        {
            saved_volume = volume;
        }
        if active
            && (configured
                || (!first
                    && (prev.size[0] == 0 || idle || last.elapsed() >= Duration::from_millis(100))))
        {
            last = Instant::now();
            let yes = |k| m.get_property::<String>(k).is_ok_and(|s| s == "yes");
            let val = |k| m.get_property::<f64>(k).unwrap_or_default().max(0.);
            let state = State {
                fps: val("container-fps"),
                display: [val("dwidth") as u32, val("dheight") as u32],
                rotation: (val("video-dec-params/rotate") as u32 / 90) % 4,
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
    if volume != saved_volume {
        let _ = std::fs::write(&settings, volume.to_string());
    }
}
impl Player {
    pub fn new(bus: Bus) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            worker: None,
            render: None,
            bus,
            rx: Some(rx),
            starting: false,
            state: State::default(),

            request: 0,
            thumb: None,
            zoom: 1.,
            pan: Vec2::ZERO,
            actual: false,
        }
    }
    fn load_library() -> Result<()> {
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
        Ok(())
    }
    fn init() -> Result<Arc<Mpv>> {
        static LOADED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        if LOADED.get().is_none() {
            Self::load_library()?;
            let _ = LOADED.set(());
        }
        let mpv = Arc::new(Mpv::with_initializer(|m| {
            for (k, v) in [
                ("config", "no"),
                ("load-scripts", "no"),
                ("access-references", "no"),
                ("sub-auto", "no"),
                ("audio-file-auto", "no"),
                ("ytdl", "no"),
                // H.264 arranca sin esperar a que se cree otro dispositivo D3D11.
                ("hwdec", "auto-safe"),
                (
                    "hwdec-codecs",
                    "hevc,vp9,av1,mpeg2video,vc1,vp8,mpeg4,prores",
                ),
                ("keep-open", "yes"),
                ("vo", "libmpv"),
                ("video-rotate", "no"),
                ("keepaspect", "no"),
                ("osd-level", "0"),
                ("demuxer-lavf-o", "protocol_whitelist=file"),
            ] {
                m.set_option(k, v)?;
            }
            Ok(())
        })?);
        Ok(mpv)
    }
    pub fn attach(
        &mut self,
        result: Result<Arc<Mpv>>,
        gpu: Option<egui_wgpu::RenderState>,
    ) -> Result<()> {
        self.starting = false;
        // Volver al inicio durante la carga descarta la cola de ese video.
        let Some(rx) = self.rx.take() else {
            return Ok(());
        };
        let mpv = result?;
        let render = render::Render::new(gpu, self.bus.1.clone(), mpv.clone())?;
        let bus = self.bus.clone();
        self.worker = Some(
            thread::Builder::new()
                .name("mpv".into())
                .spawn(move || run(mpv, bus, rx))?,
        );
        self.render = Some(render);
        Ok(())
    }
    pub fn accelerate(&mut self, gpu: egui_wgpu::RenderState) {
        if let Some(render) = &mut self.render {
            render.accelerate(gpu);
        }
    }
    pub fn sender(&self) -> Sender<Action> {
        self.tx.clone()
    }
    pub fn send(&self, a: Action) {
        let _ = self.tx.send(a);
    }
    pub fn open(&mut self, p: Option<&PathBuf>, id: u64) {
        if let Some(render) = &mut self.render {
            render.clear();
        }
        self.request = id;
        self.thumb = p.map(|_| id);
        self.state = State::default();
        if self.worker.is_none() {
            if p.is_none() {
                self.rx = None;
                return;
            }
            if self.rx.is_none() {
                let (tx, rx) = mpsc::channel();
                self.tx = tx;
                self.rx = Some(rx);
            }
            if !self.starting {
                self.starting = true;
                let bus = self.bus.clone();
                thread::spawn(move || bus.send(Event::Ready(Self::init())));
            }
        }
        self.send(Action::Load(p.cloned(), id));
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.actual = false;
    }
    pub fn update(&mut self, s: State) {
        self.state = s;
    }
    pub fn zoom_by(&mut self, f: f32) {
        if f == 0. {
            self.zoom = 1.;
            self.pan = Vec2::ZERO;
            self.actual = false;
        } else {
            self.zoom = (self.zoom * f).clamp(0.25, 16.);
        }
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
        rotation: u32,
    ) -> Option<egui::Rect> {
        let rect = ui.max_rect();
        let [w, h] = self.state.display;
        let size = Vec2::new(w.max(1) as f32, h.max(1) as f32);
        let rotated = if rotation % 2 == 1 {
            Vec2::new(size.y, size.x)
        } else {
            size
        };
        let dpi = ui.ctx().pixels_per_point();
        let fit = if self.actual {
            1. / dpi
        } else {
            (hud::stage(rect, full).size() / rotated).min_elem()
        };
        let frame = egui::Rect::from_center_size(rect.center() + self.pan, size * fit * self.zoom);
        let thumb = if w > 0 && h > 0 && self.state.time > 0.04 {
            self.thumb.take().map(|id| (id, self.bus.clone()))
        } else {
            None
        };
        let render = self.render.as_mut()?;
        // Subir sólo los píxeles necesarios. wgpu aplica el zoom, el giro y el desplazamiento.
        let pixels = size * (fit * self.zoom * dpi).min(1.);
        let id = match render.upload(pixels, thumb) {
            Ok(id) => id,
            Err(e) => {
                self.bus
                    .send(Event::Video(self.request, Err(e.to_string())));
                return None;
            }
        };
        if w == 0 || h == 0 {
            return None;
        }
        let image = egui::Image::new((id, frame.size()));
        if rotation == 0 && !full && self.zoom == 1. && !self.actual {
            image.corner_radius(8).paint_at(ui, frame);
        } else {
            image
                .rotate(
                    rotation as f32 * std::f32::consts::FRAC_PI_2,
                    Vec2::splat(0.5),
                )
                .paint_at(ui, frame);
        }
        if blocked {
            return Some(frame);
        }
        let key = |k| ui.input(|i| i.key_pressed(k));
        let ctrl = ui.input(|i| i.modifiers.ctrl);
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
            ui.ctx().request_repaint();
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
        Some(frame)
    }
    pub fn shutdown(&mut self) {
        self.rx = None;
        self.thumb = None;
        self.state = State::default();
        if let Some(w) = self.worker.take() {
            self.send(Action::Quit);
            self.render = None;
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
