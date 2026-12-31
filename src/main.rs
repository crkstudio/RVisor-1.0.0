#![windows_subsystem = "windows"]
mod args;
mod cache;
mod convert;
mod digest;
mod download;
mod first_paint;
mod glass;
mod hud;
mod instance;
mod log;
mod photo;
mod render;
mod settings;
mod update;
mod video;
use anyhow::{Context, Result};
use eframe::egui::{self, Key, Vec2, ViewportCommand as Cmd};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Instant,
};
fn local() -> PathBuf {
    PathBuf::from(
        std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| std::env::temp_dir().into_os_string()),
    )
    .join("VisorRust")
}
enum Event {
    Ready(Result<std::sync::Arc<libmpv2::Mpv>>),
    Focus,
    Play(u64),
    Options(settings::Options),
    Conversion(convert::Outcome),
    ConversionProgress,
    DownloadProgress(String),
    Downloaded(Result<Option<PathBuf>>),
    Update(update::Status),
    Checking,
    GlassAllowed(bool),
    Tint(usize),
    Theme(settings::Theme),
    Startup(Option<bool>),
    SettingsError(String),
    Video(u64, Result<String, String>),
    State(u64, video::State),
    Open(PathBuf),
    Photo(u64, Result<cache::Ready>),
    Detail(u64, Result<photo::Decoded>),
    Folder(PathBuf, Vec<PathBuf>),
}
#[derive(Clone)]
struct Bus(Sender<Event>, egui::Context);
impl Bus {
    fn send(&self, e: Event) {
        if self.0.send(e).is_ok() {
            self.1.request_repaint();
        }
    }
    fn dialog(&self) {
        let bus = self.clone();
        thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Abrir foto o video")
                .add_filter("Fotos y videos", args::TYPES)
                .pick_file()
            {
                bus.send(Event::Open(path));
            }
        });
    }
}
struct App {
    _instance: instance::Instance,
    bus: Bus,
    rx: Receiver<Event>,
    path: Option<PathBuf>,
    folder: Vec<PathBuf>,
    request: u64,
    base: Option<cache::Ready>,
    detail: Option<cache::Ready>,
    requested: bool,
    detail_failed: bool,
    meta: photo::Meta,
    frame: usize,
    next: Instant,
    downloads: download::Downloads,
    brand: Option<egui::TextureHandle>,
    tex: Option<egui::TextureHandle>,
    rotation: u32,
    zoom: Option<f32>,
    offset: Vec2,
    paused: bool,
    full: bool,
    error: String,
    bench: bool,
    measured: bool,
    scan_pending: bool,
    start: Instant,
    video: video::Player,
    is_video: bool,
    loader: cache::Loader,
    glass: glass::Glass,
    hud: hud::Hud,
    settings: settings::Settings,
    scale: f32,
    log: Sender<String>,
}
impl App {
    fn panel_theme(&self) -> settings::Theme {
        if self.glass.layer.is_some_and(|l| l.bright) {
            settings::Theme::White
        } else {
            self.settings.theme
        }
    }
    fn open(&mut self, p: PathBuf) {
        if let Err(e) = args::validate(&p) {
            self.error = e.to_string();
            return;
        }
        if !self.settings.convert.busy {
            self.settings.convert.source = None;
            self.settings.convert.last = None;
            self.settings.convert.status.clear();
        }
        self.request += 1;
        self.glass.reset();
        self.hud.show();
        self.measured = false;
        self.scan_pending = false;
        let id = self.request;
        if self.path.as_ref().and_then(|x| x.parent()) != p.parent() || !self.folder.contains(&p) {
            self.folder.clear();
        }
        self.path = Some(p.clone());
        self.base = None;
        self.detail = None;
        self.requested = false;
        self.detail_failed = false;
        self.meta = Default::default();
        self.frame = 0;
        self.tex = None;
        self.paused = false;
        self.rotation = 0;
        self.zoom = None;
        self.offset = Vec2::ZERO;
        self.error.clear();
        self.bus.1.send_viewport_cmd(Cmd::Title(format!(
            "{}  ·  Visor",
            p.file_name().unwrap_or_default().to_string_lossy()
        )));

        if self.is_video {
            self.video.open(None, id);
        }
        self.is_video = false;
        self.loader.show(id, p);
    }
    fn preload(&self) {
        if let Some(i) = self
            .folder
            .iter()
            .position(|p| Some(p) == self.path.as_ref())
        {
            self.loader.preload(
                self.request,
                self.folder[i].clone(),
                cache::neighbors(&self.folder, i),
            );
        }
    }
    fn measure(&mut self, kind: &str) {
        if self.bench && !self.measured {
            self.measured = true;
            let msg = format!("{} {} ms", kind, self.start.elapsed().as_millis());
            let _ = self.log.send(msg);
        }
    }
    fn scan(&self) {
        if !self.folder.is_empty() {
            self.preload();
            return;
        }
        if let Some(p) = self.path.clone() {
            let bus = self.bus.clone();
            thread::spawn(move || {
                if let Ok(files) = args::scan(&p) {
                    bus.send(Event::Folder(p, files))
                }
            });
        }
    }
    fn navigate(&mut self, delta: isize) {
        if let Some(i) = self
            .folder
            .iter()
            .position(|f| Some(f) == self.path.as_ref())
            && let Some(p) = self.folder.get(i.wrapping_add_signed(delta)).cloned()
        {
            self.start = Instant::now();
            self.open(p);
        }
    }
    fn focus(&self) {
        self.bus.1.send_viewport_cmd(Cmd::Minimized(false));
        self.bus.1.send_viewport_cmd(Cmd::Focus);
    }
    fn events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Ready(result) => {
                    if let Err(e) = self.video.attach(result) {
                        let _ = self.log.send(e.to_string());
                        if self.is_video {
                            self.error = "No se pudo iniciar el video".into();
                            self.scan_pending = true;
                            self.bus.1.request_repaint();
                        }
                    }
                }
                Event::Focus => self.focus(),
                Event::Play(id) if id == self.request => {
                    self.is_video = true;
                    self.video.open(self.path.as_ref(), id);
                }
                Event::Options(o) => self.settings.options = o,
                Event::Conversion(o) => self.settings.convert.finish(o),
                Event::ConversionProgress => {
                    self.settings.convert.status = "Convirtiendo la imagen…".into()
                }
                Event::Checking => self.settings.update.message = "Verificando la firma…".into(),
                Event::Update(update::Status::Launched) => self.bus.1.send_viewport_cmd(Cmd::Close),
                Event::Update(status) => self.settings.update.finish(status),
                Event::GlassAllowed(enabled) => self.glass.solid = !enabled,
                Event::Tint(t) => self.hud.tint = t % hud::COLORS.len(),
                Event::Theme(t) => self.settings.theme = t,
                Event::Startup(on) => {
                    self.settings.enabled = on;
                    if on.is_none() {
                        self.settings.error = "No se pudo configurar el inicio.".into();
                    }
                }
                Event::SettingsError(e) => self.settings.error = e,
                Event::DownloadProgress(text) => self.downloads.progress(text),
                Event::Downloaded(r) => self.downloads.finish(r),
                Event::Open(p) => {
                    self.downloads.open = false;
                    self.focus();
                    self.start = Instant::now();
                    self.open(p);
                }
                Event::Photo(id, r) if id == self.request => {
                    match r {
                        Ok(f) => {
                            self.meta = f.meta.clone();
                            self.next = Instant::now() + f.delay;
                            self.glass.bright = f.bright;
                            self.base = Some(f);
                            self.tex = None;
                            self.frame = 0;
                        }
                        Err(e) => {
                            self.error = e.to_string();
                            let _ = self.log.send(self.error.clone());
                        }
                    }
                    self.hud.show();
                    self.scan_pending = true;
                    self.bus.1.request_repaint();
                    if self.meta.preview {
                        break;
                    }
                }
                Event::Detail(id, r) if id == self.request => {
                    self.requested = false;
                    if self.zoom.is_some() {
                        match r.and_then(|d| cache::Ready::upload(&self.bus.1, d)) {
                            Ok(photo) => {
                                self.next = Instant::now() + photo.delay;
                                self.frame = 0;
                                self.tex = None;
                                self.detail = Some(photo);
                            }
                            Err(e) => {
                                let _ = self.log.send(format!("Zoom: {e}"));
                                self.detail_failed = true;
                            }
                        }
                    }
                }
                Event::Folder(path, f) if self.path.as_ref() == Some(&path) => {
                    self.folder = f;
                    self.preload();
                }
                Event::Video(id, r) if self.request == id => {
                    match r {
                        Ok(info) => {
                            self.glass.visible();
                            self.hud.show();
                            self.measure(&info)
                        }
                        Err(e) => {
                            self.error = e;
                            let _ = self.log.send(self.error.clone());
                        }
                    }
                    self.scan_pending = true;
                    self.bus.1.request_repaint();
                }
                Event::State(id, s) if self.request == id => self.video.update(s),

                _ => {}
            }
        }
    }
    fn keys(&mut self, ui: &egui::Ui) {
        let key = |k| ui.input(|i| i.key_pressed(k));
        let ctrl = ui.input(|i| i.modifiers.ctrl);
        if ctrl && (key(Key::E) || key(Key::Comma)) {
            self.settings.tab = if key(Key::E) { 2 } else { 0 };
            self.settings.open = true;
            let _ = self.log.send("inicio?".into());
            return;
        }
        if key(Key::O) && ctrl {
            self.bus.dialog()
        }
        if key(Key::ArrowRight) && !ctrl {
            self.navigate(1)
        }
        if key(Key::ArrowLeft) && !ctrl {
            self.navigate(-1)
        }
        if key(Key::Space) {
            self.paused = !self.paused;
        }
        if key(Key::R) {
            self.rotation = (self.rotation + 1) % 4;
            self.zoom = None;
            self.offset = Vec2::ZERO;
        }
        if key(Key::Num0) || key(Key::Num1) {
            self.zoom = key(Key::Num1).then_some(1.);
            self.offset = Vec2::ZERO;
        }
        if key(Key::Escape) && !self.full {
            ui.ctx().send_viewport_cmd(Cmd::Close)
        }
        if key(Key::F)
            || key(Key::Escape) && self.full
            || ui.input(|i| {
                i.pointer
                    .button_double_clicked(egui::PointerButton::Primary)
                    && (i
                        .pointer
                        .hover_pos()
                        .is_some_and(|p| !hud::hit(ui.max_rect(), p)))
            })
        {
            self.full = !self.full;
            ui.ctx().send_viewport_cmd(Cmd::Fullscreen(self.full));
        }
    }
    fn photo(&mut self, ui: &mut egui::Ui) {
        let Some(base) = &self.base else { return };
        let rect = ui.max_rect();
        // El zoom se expresa en píxeles de la imagen original, incluso durante la carga.
        let size = Vec2::new(self.meta.size[0] as f32, self.meta.size[1] as f32)
            / ui.ctx().pixels_per_point();
        let rotated = if self.rotation % 2 == 1 {
            Vec2::new(size.y, size.x)
        } else {
            size
        };
        let mut factor = self
            .zoom
            .unwrap_or_else(|| (rect.size() / rotated).min_elem().min(1.));
        let scroll = if self.settings.open {
            0.
        } else {
            ui.input(|i| i.smooth_scroll_delta().y)
        };
        if scroll != 0.
            && let Some(pos) = ui.input(|i| i.pointer.hover_pos())
        {
            let new = (factor * (scroll * self.settings.options.speed()).exp()).clamp(0.001, 64.);
            self.offset += (pos - rect.center() - self.offset) * (1. - new / factor);
            factor = new;
            self.zoom = Some(new);
        }
        self.scale = factor;
        if !self.settings.open
            && ui.input(|i| {
                i.pointer.primary_down()
                    && i.pointer.press_origin().is_some_and(|p| !hud::hit(rect, p))
            })
        {
            self.offset += ui.input(|i| i.pointer.delta());
        }
        let fit = (rect.size() / rotated).min_elem().min(1.);
        let needs_detail = self.zoom.is_some()
            && factor > fit
            && !self.meta.preview
            && base.first.resolution() != self.meta.size.map(|d| d as usize);
        if needs_detail
            && self.detail.is_none()
            && !self.requested
            && !self.detail_failed
            && let Some(path) = self.path.clone()
        {
            self.requested = true;
            self.loader.detail(self.request, path);
        }
        if !needs_detail {
            self.detail_failed = false;
        }
        if !needs_detail && self.detail.take().is_some() {
            self.frame = 0;
            self.tex = None;
            self.next = Instant::now() + base.delay;
        }
        let active = self.detail.as_ref().unwrap_or(base);
        let now = Instant::now();
        if !active.rest.is_empty() && !self.paused {
            if now >= self.next {
                self.frame = (self.frame + 1) % (active.rest.len() + 1);
                self.next = now
                    + if self.frame == 0 {
                        active.delay
                    } else {
                        active.rest[self.frame - 1].1
                    };
                self.tex = None;
            }
            ui.ctx()
                .request_repaint_after(self.next.saturating_duration_since(now));
        }
        let tex = self.tex.get_or_insert_with(|| {
            if self.frame == 0 {
                active.first.clone()
            } else {
                ui.ctx().load_texture(
                    "animación",
                    active.rest[self.frame - 1].0.clone(),
                    egui::TextureOptions::LINEAR,
                )
            }
        });
        egui::Image::new(&*tex)
            .rotate(
                self.rotation as f32 * std::f32::consts::FRAC_PI_2,
                Vec2::splat(0.5),
            )
            .paint_at(
                ui,
                egui::Rect::from_center_size(rect.center() + self.offset, size * factor),
            );
    }
}
impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.settings.theme == settings::Theme::Glass
            && ui.input(|i| {
                i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::WindowFocused(true)))
            })
        {
            let _ = self.log.send("vidrio?".into());
        }
        if self.loader.monitor(ui)
            && !self.is_video
            && let Some(path) = self.path.clone()
        {
            self.request += 1;
            self.requested = false;
            self.detail_failed = false;
            self.loader.show(self.request, path);
        }
        if let Some(p) = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_owned())) {
            self.bus.send(Event::Open(p));
        }
        if std::mem::take(&mut self.scan_pending) {
            self.scan();
        }
        self.events();
        if !self.settings.open && !self.downloads.open {
            self.keys(ui);
        }
        let rect = ui.max_rect();
        let theme = self.settings.theme;
        theme.background(ui);
        if self.is_video && self.error.is_empty() {
            if self.settings.open {
                render::paint(ui)
            } else {
                self.video.draw(ui, self.settings.options);
            }
        } else {
            self.photo(ui);
        }
        if !self.settings.open
            && !self.downloads.open
            && (self.path.is_none() || !self.error.is_empty())
        {
            let compact = rect.height() < 360.;
            let c = rect.center() + Vec2::new(0., if compact { -12. } else { 6. });
            let logo = self.brand.get_or_insert_with(|| {
                let pixels = include_bytes!("../marca/simbolo.alpha")
                    .iter()
                    .map(|&a| egui::Color32::from_white_alpha(a))
                    .collect();
                ui.ctx().load_texture(
                    "Visor",
                    egui::ColorImage::new([192, 192], pixels),
                    egui::TextureOptions::LINEAR,
                )
            });
            let p = ui.painter();
            if rect.height() >= 264. {
                p.image(
                    logo.id(),
                    egui::Rect::from_center_size(
                        c - Vec2::new(0., if compact { 82. } else { 112. }),
                        Vec2::splat(if compact { 54. } else { 100. }),
                    ),
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                    theme.ink(),
                );
            }
            if !compact {
                p.text(
                    c + Vec2::new(0., 66.),
                    egui::Align2::CENTER_CENTER,
                    "Ctrl + O",
                    egui::FontId::proportional(13.),
                    theme.muted(),
                );
            }
            let label = if self.error.is_empty() {
                "Arrastrá una foto o un video"
            } else {
                &self.error
            };
            ui.painter().text(
                c - Vec2::new(0., 34.),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(18.),
                theme.ink(),
            );
            if ui
                .put(
                    egui::Rect::from_center_size(c + Vec2::new(0., 22.), Vec2::new(132., 42.)),
                    egui::Button::new(egui::RichText::new("Abrir").size(16.).color(theme.bg()))
                        .fill(theme.ink())
                        .corner_radius(21.),
                )
                .clicked()
            {
                self.bus.dialog();
            }
            for (i, label) in ["Descargar video", "Convertir imágenes"].iter().enumerate() {
                let center = c + Vec2::new(
                    if i == 0 { -83. } else { 83. },
                    if compact { 79. } else { 118. },
                );
                let button =
                    egui::Button::new(egui::RichText::new(*label).size(15.).color(theme.ink()))
                        .fill(theme.surface())
                        .stroke((1., theme.edge()))
                        .corner_radius(20.);
                if ui
                    .put(
                        egui::Rect::from_center_size(center, Vec2::new(156., 40.)),
                        button,
                    )
                    .clicked()
                {
                    if i == 0 {
                        self.downloads.open = true;
                    } else {
                        self.settings.tab = 2;
                        self.settings.open = true;
                        let _ = self.log.send("inicio?".into());
                    }
                }
            }
        }
        if self.tex.is_some() || self.path.is_none() || !self.error.is_empty() {
            self.glass.visible();
        }
        let alpha = if self.settings.open || self.path.is_none() {
            1.
        } else {
            self.hud.opacity(ui, self.settings.options.seconds())
        };
        self.glass
            .update(ui, frame, theme == settings::Theme::Glass && alpha > 0.);
        if !self.settings.open && !self.downloads.open {
            self.overlay(ui, alpha);
            if self.path.is_none()
                && let Some(v) = self.settings.update.available()
            {
                let rect = egui::Rect::from_min_size(
                    ui.max_rect().min + Vec2::splat(16.),
                    Vec2::new(180., 34.),
                );
                if ui
                    .put(
                        rect,
                        egui::Button::new(
                            egui::RichText::new(format!("Actualizar a {v}")).color(theme.ink()),
                        )
                        .fill(theme.surface())
                        .corner_radius(17.),
                    )
                    .clicked()
                {
                    self.settings.tab = 4;
                    self.settings.open = true;
                    self.settings.error.clear();
                }
            }
        }
        if self.settings.open {
            self.menu(ui);
        } else if self.downloads.open {
            self.downloads.show(ui, self.panel_theme(), &self.bus);
        }
        if self.tex.is_some() {
            self.measure(&format!(
                "{} {}x{}",
                self.meta.format, self.meta.size[0], self.meta.size[1]
            ));
        }
    }
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.glass.shutdown(gl);
        self.video.shutdown();
    }
}
fn run() -> Result<()> {
    let start = Instant::now();
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
    }
    let (bench, path) = args::parse(
        std::env::args_os()
            .skip(1)
            .map(|s| s.into_string().ok().context("Ruta inválida"))
            .collect::<Result<Vec<_>>>()?,
    )?;
    let Some(instance) = instance::claim(path.as_deref())? else {
        return Ok(());
    };
    let initial = path.clone().and_then(cache::Initial::start);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(egui::IconData {
                rgba: include_bytes!("../marca/visor.rgba").to_vec(),
                width: 64,
                height: 64,
            })
            .with_inner_size([960., 600.])
            .with_min_inner_size([360., 220.])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "Visor",
        options,
        Box::new(move |cc| {
            let (tx, rx) = mpsc::channel();
            let bus = Bus(tx, cc.egui_ctx.clone());
            use eframe::glow::{self, HasContext};
            let max = cc
                .gl
                .as_ref()
                .map(|gl| unsafe { gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) })
                .unwrap_or(2048)
                .clamp(2048, 32768) as u32;
            let video = video::Player::new(cc, bus.clone())?;
            instance.listen(bus.clone())?;
            let _instance = instance;
            let mut app = App {
                _instance,
                loader: cache::Loader::new(bus.clone(), max, initial),
                log: log::start(bench, bus.clone()),
                glass: glass::Glass::default(),
                hud: hud::Hud::new(),
                settings: Default::default(),
                scale: 1.,
                bus,
                rx,
                path: None,
                folder: vec![],
                request: 0,
                base: None,
                detail: None,
                requested: false,
                detail_failed: false,
                meta: Default::default(),
                frame: 0,
                next: start,
                downloads: Default::default(),
                brand: None,
                tex: None,
                rotation: 0,
                zoom: None,
                offset: Vec2::ZERO,
                paused: false,
                full: false,
                error: String::new(),
                bench,
                measured: false,
                scan_pending: false,
                start,
                video,
                is_video: false,
            };
            if bench && let Some(t) = first_paint::presented() {
                let _ = app.log.send(format!(
                    "Primera imagen GDI {} ms",
                    t.saturating_duration_since(start).as_millis()
                ));
            }
            if let Some(p) = path {
                app.open(p);
            }
            if !bench {
                app.settings.update.start(app.bus.clone());
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}
fn main() {
    if let Err(e) = run() {
        let msg = format!("{e:#}")
            .encode_utf16()
            .chain([0])
            .collect::<Vec<_>>();
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                msg.as_ptr(),
                windows_sys::w!("Visor"),
                16,
            );
        }
    }
}
