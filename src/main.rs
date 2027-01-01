#![windows_subsystem = "windows"]
mod args;
mod cache;
mod convert;
mod digest;
mod download;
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
    Notice(String),
    Thumbnail(u64, Vec<u8>),
    Play(u64),
    Options(settings::Options),
    Conversion(convert::Outcome),
    ConversionProgress(usize, usize),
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
    Vector(u64, photo::SvgView, Result<egui::ColorImage>),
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
                .add_filter("Fotos y videos", &[args::IMAGES, args::VIDEOS].concat())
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
    vector: Option<(photo::SvgView, egui::TextureHandle)>,
    requested: bool,
    detail_failed: bool,
    meta: photo::Meta,
    frame: usize,
    next: Instant,
    downloads: download::Downloads,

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
    logo: egui::TextureHandle,
    glass: glass::Glass,
    chrome: glass::Chrome,
    hud: hud::Hud,
    settings: settings::Settings,
    scale: f32,
    log: Sender<String>,
}
impl App {
    fn open(&mut self, p: PathBuf) {
        if let Err(e) = args::validate(&p) {
            self.error = e.to_string();
            return;
        }
        if !self.settings.convert.busy {
            self.settings.convert.sources.clear();
            self.settings.convert.last = None;
            self.settings.convert.status.clear();
        }
        self.request += 1;
        self.glass.reset();
        self.hud.reset();
        self.hud.show();
        self.measured = false;
        self.scan_pending = false;
        let id = self.request;
        if self.path.as_ref().and_then(|x| x.parent()) != p.parent() || !self.folder.contains(&p) {
            self.folder.clear();
        }
        self.path = Some(p.clone());
        self.base = None;
        self.vector = None;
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
                Event::Thumbnail(id, data) if id == self.request => self.hud.set_thumbnail(data),
                Event::Notice(msg) => self.hud.notice(msg),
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
                Event::ConversionProgress(i, total) => {
                    self.settings.convert.status = format!("Convirtiendo {i} de {total}…")
                }
                Event::Checking => self.settings.update.message = "Verificando la firma…".into(),
                Event::Update(update::Status::Launched) => self.bus.1.send_viewport_cmd(Cmd::Close),
                Event::Update(status) => self.settings.update.finish(status, &self.bus),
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
                            self.vector = None;
                            self.detail = None;
                            self.meta = f.meta.clone();
                            self.next = Instant::now() + f.delay;
                            self.glass.bright = f.bright;
                            self.remember(f.thumb.clone());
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
                Event::Vector(id, view, result) if id == self.request => {
                    self.requested = false;
                    match result {
                        Ok(image) => {
                            let opts = egui::TextureOptions::LINEAR;
                            if let Some((old, tex)) = &mut self.vector
                                && old.size == view.size
                            {
                                tex.set_partial([0, 0], image, opts);
                                *old = view;
                            } else {
                                self.vector =
                                    Some((view, self.bus.1.load_texture("SVG", image, opts)));
                            }
                        }
                        Err(e) => {
                            let _ = self.log.send(format!("SVG: {e}"));
                            self.detail_failed = true;
                        }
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
                Event::State(id, s) if self.request == id => {
                    let first = self.video.state.size[0] == 0;
                    self.video.update(s);
                    if first && self.video.state.size[0] > 0 {
                        self.remember(vec![]);
                    }
                }

                _ => {}
            }
        }
    }
    fn keys(&mut self, ui: &egui::Ui) {
        let key = |k| ui.input(|i| i.key_pressed(k));
        let ctrl = ui.input(|i| i.modifiers.ctrl);
        if self.shortcuts(ui) {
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
            if self.path.is_some() {
                self.home();
                return;
            }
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
    fn photo(&mut self, ui: &mut egui::Ui) -> Option<egui::Rect> {
        let base = self.base.as_ref()?;
        let rect = hud::stage(
            ui.max_rect(),
            self.full || self.hud.hidden || self.settings.theme == settings::Theme::Glass,
        );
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
        let scroll = if self.settings.open || self.hud.blocked() || self.downloads.open {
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
            && !self.hud.blocked()
            && !self.downloads.open
            && ui.input(|i| {
                i.pointer.primary_down()
                    && i.pointer
                        .press_origin()
                        .is_some_and(|p| !hud::hit(ui.max_rect(), p))
            })
        {
            self.offset += ui.input(|i| i.pointer.delta());
        }
        let mut frame = egui::Rect::from_center_size(rect.center() + self.offset, size * factor);
        if let Some(tree) = &self.meta.vector {
            let dpi = ui.ctx().pixels_per_point();
            let extent = frame.size() * dpi;
            let [w, h] = base.first.resolution();
            let mut texture = &base.first;
            if extent.x > w as f32 + 0.01 || extent.y > h as f32 + 0.01 {
                let (crop, view) =
                    svg_crop(frame, ui.max_rect(), self.rotation, self.hud.flip, dpi)?;
                if let Some((_, tex)) = self.vector.as_ref().filter(|(old, _)| *old == view) {
                    texture = tex;
                    frame = crop;
                } else if !self.requested && !self.detail_failed {
                    self.requested = true;
                    self.loader.vector(self.request, tree.clone(), view);
                }
            } else {
                self.vector = None;
                self.detail_failed = false;
            }
            self.tex = Some(texture.clone());
        }
        let fit = (rect.size() / rotated).min_elem().min(1.);
        let needs_detail = self.meta.vector.is_none()
            && self.zoom.is_some()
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
        if !needs_detail && self.meta.vector.is_none() {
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
        let image = egui::Image::new(&*tex).uv(if self.hud.flip {
            egui::Rect::from_min_max(egui::pos2(1., 0.), egui::pos2(0., 1.))
        } else {
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.))
        });
        if self.rotation == 0 && !self.full && !self.hud.hidden && self.zoom.is_none() {
            image.corner_radius(8).paint_at(ui, frame);
        } else {
            image
                .rotate(
                    self.rotation as f32 * std::f32::consts::FRAC_PI_2,
                    Vec2::splat(0.5),
                )
                .paint_at(ui, frame);
        }
        Some(frame)
    }
}
// Recortar en coordenadas del SVG antes de aplicar el giro y el espejo del visor.
fn svg_crop(
    frame: egui::Rect,
    window: egui::Rect,
    rotation: u32,
    flip: bool,
    dpi: f32,
) -> Option<(egui::Rect, photo::SvgView)> {
    let turn = |v: Vec2, n: u32| match n % 4 {
        1 => egui::vec2(-v.y, v.x),
        2 => -v,
        3 => egui::vec2(v.y, -v.x),
        _ => v,
    };
    let center = frame.center();
    let visible = egui::Rect::from_center_size(
        center + turn(window.center() - center, 4 - rotation % 4),
        turn(window.size(), rotation).abs(),
    );
    let crop = visible.intersect(frame);
    if !crop.is_positive() {
        return None;
    }
    let x = if flip {
        frame.right() - crop.right()
    } else {
        crop.left() - frame.left()
    };
    let size = (crop.size() * dpi).ceil();
    let view = photo::SvgView {
        size: [size.x as u32, size.y as u32],
        extent: (frame.size() * dpi).into(),
        origin: [x * dpi, (crop.top() - frame.top()) * dpi],
    };
    let target =
        egui::Rect::from_center_size(center + turn(crop.center() - center, rotation), crop.size());
    Some((target, view))
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        self.chrome
            .background(self.settings.theme.bg())
            .to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if ui.input(|i| i.modifiers.alt && i.key_pressed(Key::F4)) {
            ui.ctx().send_viewport_cmd(Cmd::Close);
        }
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
        self.settings
            .update
            .advance(&self.bus, self.settings.convert.busy || self.downloads.busy);
        if !self.settings.open && !self.downloads.open {
            self.keys(ui);
        }
        if self.settings.options.system {
            self.settings.theme = if ui.ctx().system_theme() == Some(egui::Theme::Light) {
                settings::Theme::White
            } else {
                settings::Theme::Black
            };
        }
        let theme = self.settings.theme;
        let home = !self.settings.open && (self.path.is_none() || !self.error.is_empty());
        let glass = theme == settings::Theme::Glass;
        self.chrome
            .sync(ui, home || glass, glass && !self.glass.solid);
        let media = !home && !self.settings.open;
        let mut media_frame = None;
        let mut rotation = self.rotation;
        if !media {
            self.glass.bright = false;
        } else if self.is_video {
            rotation = (rotation + self.video.state.rotation) % 4;
            media_frame = self.video.draw(
                ui,
                self.settings.options,
                self.downloads.open || self.hud.has_menu(),
                self.full || self.hud.hidden || glass,
                rotation,
            );
        } else {
            media_frame = self.photo(ui);
            self.glass.bright = self.base.as_ref().is_some_and(|f| f.bright);
        }

        let alpha = if self.settings.open
            || self.path.is_none()
            || self.hud.blocked()
            || !self.error.is_empty()
        {
            1.
        } else {
            self.hud.opacity(ui, self.settings.options.seconds())
        };
        self.glass.layer = None;
        if media
            && glass
            && !self.glass.solid
            && alpha > 0.
            && !self.hud.hidden
            && !self.downloads.open
            && let Some(gpu) = frame.wgpu_render_state()
            && let Some(rect) = media_frame
        {
            if self.is_video {
                if let Some(texture) = self.video.texture() {
                    self.glass.update(ui, gpu, texture, rect, rotation, false);
                }
            } else if let Some(tex) = &self.tex {
                let renderer = gpu.renderer.read();
                if let Some(texture) = renderer.texture(&tex.id()).and_then(|t| t.texture.as_ref())
                {
                    self.glass
                        .update(ui, gpu, texture, rect, self.rotation, self.hud.flip);
                } else {
                    // egui sube las imágenes nuevas después del primer pase.
                    ui.ctx().request_repaint();
                }
            }
        }
        if self.settings.open {
            self.menu(ui);
        } else {
            if home {
                self.welcome(ui);
            } else {
                self.overlay(ui, alpha);
            }
            if self.downloads.open {
                self.downloads.show(ui, theme, &self.bus);
            }
        }
        if self.tex.is_some() {
            self.measure(&format!(
                "{} {}x{}",
                self.meta.format, self.meta.size[0], self.meta.size[1]
            ));
        }
    }
    fn on_exit(&mut self) {
        self.chrome.hide();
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
    let mut options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_icon(egui::IconData {
                rgba: include_bytes!("../marca/visor.rgba").to_vec(),
                width: 64,
                height: 64,
            })
            .with_transparent(true)
            .with_decorations(path.is_some())
            .with_inner_size([960., 600.])
            .with_min_inner_size([360., 220.])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    options.wgpu_options.surface = eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY;
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        use std::sync::Arc;
        setup
            .instance_descriptor
            .backend_options
            .dx12
            .presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
        // Preferir composición nativa sin forzar un adaptador por software sobre otra GPU.
        setup.native_adapter_selector = Some(Arc::new(|adapters, surface| {
            adapters
                .iter()
                .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
                .min_by_key(|a| {
                    let info = a.get_info();
                    (
                        info.device_type == wgpu::DeviceType::Cpu,
                        info.backend != wgpu::Backend::Dx12,
                        info.device_type != wgpu::DeviceType::IntegratedGpu,
                    )
                })
                .cloned()
                .ok_or_else(|| "No hay una GPU compatible".to_owned())
        }));
        let descriptor = setup.device_descriptor.clone();
        setup.device_descriptor = Arc::new(move |adapter| wgpu::DeviceDescriptor {
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..descriptor(adapter)
        });
    }
    eframe::run_native(
        "Visor",
        options,
        Box::new(move |cc| {
            hud::fonts(&cc.egui_ctx);
            let (tx, rx) = mpsc::channel();
            let bus = Bus(tx, cc.egui_ctx.clone());
            let gpu = cc.wgpu_render_state.as_ref().context("Falta wgpu")?;
            let max = gpu.device.limits().max_texture_dimension_2d;
            let video = video::Player::new(bus.clone(), gpu.clone());
            instance.listen(bus.clone())?;
            let _instance = instance;
            let mut app = App {
                _instance,
                loader: cache::Loader::new(bus.clone(), max, initial),
                log: log::start(bench, bus.clone()),
                logo: cc.egui_ctx.load_texture(
                    "RVisor",
                    egui::ColorImage::from_rgba_unmultiplied(
                        [64, 64],
                        include_bytes!("../marca/visor.rgba"),
                    ),
                    egui::TextureOptions::LINEAR,
                ),
                glass: glass::Glass::default(),
                chrome: glass::Chrome::new(
                    cc,
                    path.is_none(),
                    gpu.adapter.get_info().backend == wgpu::Backend::Dx12,
                ),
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
                vector: None,
                requested: false,
                detail_failed: false,
                meta: Default::default(),
                frame: 0,
                next: start,
                downloads: Default::default(),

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
