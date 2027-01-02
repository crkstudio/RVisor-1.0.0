use super::*;
use anyhow::Context as _;
use egui::{Context, ViewportId};
use egui_cpu::{BufferMutRef, BufferState, ColorFieldOrder, Renderer};
use egui_wgpu::{RenderState, SurfaceConfig, WgpuConfiguration, WgpuSetup, winit::Painter};
use egui_winit::winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{num::NonZeroU32, sync::Arc};
use windows_sys::Win32::Graphics::{Dwm::*, Gdi::*};

const ROOT: ViewportId = ViewportId::ROOT;
const ICON: &[u8] = include_bytes!("../marca/visor.rgba");

pub fn logo(ctx: &Context) -> egui::TextureHandle {
    ctx.load_texture(
        "RVisor",
        egui::ColorImage::from_rgba_unmultiplied([64, 64], ICON),
        egui::TextureOptions::LINEAR,
    )
}

pub struct Display {
    pub window: Arc<Window>,
    hwnd: isize,
    input: egui_winit::State,
    info: egui::ViewportInfo,
    gpu: Option<Painter>,
    pending: Option<Receiver<Result<Painter>>>,
    device: Option<Sender<RenderState>>,
    uploads: egui::TexturesDelta,
    cpu: Renderer,
    pixels: Vec<[u8; 4]>,
    sync_fonts: bool,
    next: Option<Instant>,
    release_at: Option<Instant>,
}

impl Display {
    pub fn new(ctx: &Context, media: bool) -> Result<(EventLoop<Instant>, Self)> {
        let events = EventLoop::<Instant>::with_user_event().build()?;
        let proxy = events.create_proxy();
        ctx.set_request_repaint_callback(move |request| {
            if let Some(at) = Instant::now().checked_add(request.delay) {
                let _ = proxy.send_event(at);
            }
        });
        let viewport = egui::ViewportBuilder::default()
            .with_title("Visor")
            .with_icon(egui::IconData {
                rgba: ICON.to_vec(),
                width: 64,
                height: 64,
            })
            .with_decorations(media)
            .with_inner_size([960., 600.])
            .with_min_inner_size([360., 220.])
            .with_drag_and_drop(true);
        let attrs = egui_winit::create_winit_window_attributes(ctx, viewport.clone());
        #[allow(deprecated)] // En Windows la primera carga necesita el HWND antes del bucle.
        let window = Arc::new(events.create_window(attrs)?);
        egui_winit::apply_viewport_builder_to_window(ctx, &window, &viewport);
        let RawWindowHandle::Win32(handle) = window.window_handle()?.as_raw() else {
            anyhow::bail!("Falta la ventana de Windows");
        };
        let hwnd = handle.hwnd.get();
        for attr in [
            DWMWA_TRANSITIONS_FORCEDISABLED,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
        ] {
            unsafe {
                DwmSetWindowAttribute(hwnd as _, attr as u32, std::ptr::from_ref(&1i32).cast(), 4)
            };
        }
        let input = egui_winit::State::new(
            ctx.clone(),
            ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(8192),
        );
        let mut info = egui::ViewportInfo::default();
        egui_winit::update_viewport_info(&mut info, ctx, &window, true);
        Ok((
            events,
            Self {
                window,
                hwnd,
                input,
                info,
                gpu: None,
                pending: None,
                device: None,
                uploads: Default::default(),
                cpu: Renderer::new(ColorFieldOrder::Bgra),
                pixels: Vec::new(),
                sync_fonts: false,
                next: None,
                release_at: None,
            },
        ))
    }

    pub fn start(&mut self, device: Sender<RenderState>) {
        self.release_at = None;
        self.device = Some(device);
    }

    fn prepare(&mut self, ctx: &Context) {
        if self.device.is_none() || self.pending.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let painter = if wgpu::Backends::from_env().is_some() {
                Self::painter(&ctx, false)
            } else {
                Self::painter(&ctx, true).or_else(|_| Self::painter(&ctx, false))
            };
            if tx.send(painter).is_ok() {
                ctx.request_repaint();
            }
        });
    }

    pub fn finish(&mut self, video: &mut video::Player) -> Result<()> {
        let Some(rx) = &self.pending else {
            return Ok(());
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return Ok(()),
            Err(_) => Err(anyhow::anyhow!("Se interrumpió el inicio de wgpu")),
        };
        self.pending = None;
        let Some(device) = self.device.take() else {
            return Ok(());
        };
        let mut painter = result?;
        // Solo el hilo de la ventana puede obtener el HWND de winit.
        pollster::block_on(painter.set_window(ROOT, Some(self.window.clone())))?;
        let state = painter.render_state().context("Falta wgpu")?;
        video.accelerate(state.clone());
        let _ = device.send(state);
        self.gpu = Some(painter);
        self.cpu = Renderer::new(ColorFieldOrder::Bgra);
        self.pixels = Vec::new();
        self.sync_fonts = true;
        Ok(())
    }

    fn painter(ctx: &Context, hardware_dx12: bool) -> Result<Painter> {
        let mut config =
            WgpuConfiguration::default().with_surface_config(SurfaceConfig::LOW_LATENCY);
        if let WgpuSetup::CreateNew(setup) = &mut config.wgpu_setup {
            if hardware_dx12 {
                setup.instance_descriptor.backends = wgpu::Backends::DX12;
            }
            setup
                .instance_descriptor
                .backend_options
                .dx12
                .presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
        }
        let instance = pollster::block_on(config.wgpu_setup.new_instance());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            ..Default::default()
        }))?;
        if hardware_dx12 && adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            anyhow::bail!("Sin aceleración DX12");
        }
        let mut desc = wgpu::DeviceDescriptor::default();
        desc.memory_hints = wgpu::MemoryHints::MemoryUsage;
        desc.required_limits.max_non_sampler_bindings = 65_536;
        let (device, queue) = pollster::block_on(adapter.request_device(&desc))?;
        config.wgpu_setup = WgpuSetup::Existing(egui_wgpu::WgpuSetupExisting {
            instance,
            adapter,
            device,
            queue,
        });
        Ok(pollster::block_on(Painter::new(
            ctx.clone(),
            config,
            false,
            Default::default(),
        )))
    }

    pub fn render_state(&self) -> Option<RenderState> {
        self.gpu.as_ref()?.render_state()
    }

    pub fn home(&mut self) {
        self.pending = None;
        self.device = None;
        self.uploads.clear();
        self.gpu = None;
        self.cpu = Renderer::new(ColorFieldOrder::Bgra);
        self.sync_fonts = true;
        self.window.request_redraw();
        self.release_at = Some(Instant::now() + std::time::Duration::from_secs(1));
    }

    pub fn idle(&mut self, ctx: &Context) {
        let Some(at) = self.release_at else { return };
        if at > Instant::now() {
            ctx.request_repaint_after(at.saturating_duration_since(Instant::now()));
            return;
        }
        self.release_at = None;
        // Una sola vez tras descargar la escena. Windows puede recuperar estas páginas si hacen falta.
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        unsafe {
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    fn paint(&mut self, ctx: &Context, mut out: egui::FullOutput, bg: egui::Color32) {
        let size = self.window.inner_size();
        // Hasta el primer cuadro de GPU compartimos las imágenes (Arc) con el pintor de CPU.
        if self.device.is_some() {
            self.uploads.append(out.textures_delta.clone());
        } else if self.gpu.is_none() {
            self.uploads.clear();
        } else if !self.uploads.is_empty() {
            self.uploads.append(std::mem::take(&mut out.textures_delta));
            out.textures_delta = std::mem::take(&mut self.uploads);
        }
        if std::mem::take(&mut self.sync_fonts) {
            // egui normalmente sólo envía los glifos nuevos.
            out.textures_delta.push(
                egui::TextureId::default(),
                egui::epaint::ImageDelta::full(
                    ctx.fonts(|f| f.image()),
                    egui::TextureOptions::LINEAR,
                ),
            );
        }
        if let Some(gpu) = &mut self.gpu {
            let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
            gpu.paint_and_update_textures(
                ROOT,
                out.pixels_per_point,
                bg.to_normalized_gamma_f32(),
                &jobs,
                &mut out.textures_delta,
                vec![],
                &self.window,
            );
            return;
        }
        let (w, h) = (size.width.max(1), size.height.max(1));
        let len = w as usize * h as usize;
        if self.pixels.len() != len {
            self.pixels.resize(len, [0; 4]);
            if self.pixels.capacity() > len * 2 {
                self.pixels.shrink_to_fit();
            }
        }
        let mut buffer = BufferMutRef::new(&mut self.pixels, w, h);
        self.cpu
            .render(&mut buffer, BufferState::LastFrame, ctx, &mut out);
        let mut bitmap = BITMAPINFO::default();
        bitmap.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        };
        unsafe {
            let dc = GetDC(self.hwnd as _);
            if !dc.is_null() {
                SetDIBitsToDevice(
                    dc,
                    0,
                    0,
                    w,
                    h,
                    0,
                    0,
                    0,
                    h,
                    self.pixels.as_ptr().cast(),
                    &bitmap,
                    DIB_RGB_COLORS,
                );
                ReleaseDC(self.hwnd as _, dc);
            }
        }
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        self.uploads.clear();
    }
}

impl App {
    fn redraw(&mut self, events: &ActiveEventLoop) {
        let ctx = self.bus.1.clone();
        let d = &mut self.display;
        d.next = None;
        egui_winit::update_viewport_info(&mut d.info, &ctx, &d.window, false);
        let mut raw = d.input.take_egui_input(&d.window);
        raw.viewports.insert(ROOT, d.info.clone());
        let mut out = ctx.run_ui(raw, |ui| {
            let background = ui.painter().add(egui::Shape::Noop);
            self.ui(ui);
            ui.painter().set(
                background,
                egui::Shape::rect_filled(ui.max_rect(), 0., self.settings.theme.bg()),
            );
        });
        let d = &mut self.display;
        d.input.handle_platform_output_with_event_loop(
            &d.window,
            events,
            std::mem::take(&mut out.platform_output),
        );
        if let Some(view) = out.viewport_output.remove(&ROOT) {
            let mut actions = vec![];
            egui_winit::process_viewport_commands(
                &ctx,
                &mut d.info,
                view.commands,
                &d.window,
                &mut actions,
            );
            for action in actions {
                if matches!(action, egui_winit::ActionRequested::Paste)
                    && let Some(text) = d.input.clipboard_text()
                {
                    d.input
                        .egui_input_mut()
                        .events
                        .push(egui::Event::Paste(text));
                    d.window.request_redraw();
                }
            }
            if d.info.close_requested() {
                events.exit();
            }
            d.next = Instant::now().checked_add(view.repaint_delay);
        }
        d.paint(&ctx, out, self.settings.theme.bg());
        if self.base.is_some() || self.video.state.display[0] > 0 {
            d.prepare(&ctx);
        }
    }
}

impl ApplicationHandler<Instant> for App {
    fn resumed(&mut self, _: &ActiveEventLoop) {
        self.display.window.set_visible(true);
        self.display.window.request_redraw();
    }
    fn user_event(&mut self, _: &ActiveEventLoop, at: Instant) {
        self.display.next = Some(self.display.next.map_or(at, |t| t.min(at)));
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let d = &mut self.display;
        events.set_control_flow(match d.next {
            Some(t) if t <= Instant::now() => {
                d.next = None;
                d.window.request_redraw();
                ControlFlow::Wait
            }
            Some(t) => ControlFlow::WaitUntil(t),
            None => ControlFlow::Wait,
        });
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::RedrawRequested) {
            return self.redraw(events);
        }
        let d = &mut self.display;
        if d.input.on_window_event(&d.window, &event).repaint {
            d.window.request_redraw();
        }
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) => {
                d.cpu.clear_cache();
                if let (Some(gpu), Some(w), Some(h)) = (
                    &mut d.gpu,
                    NonZeroU32::new(size.width),
                    NonZeroU32::new(size.height),
                ) {
                    gpu.on_window_resized(ROOT, w, h);
                }
            }
            _ => {}
        }
    }
}
