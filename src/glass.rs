//! HyperGlass de RustyFiles adaptado a las texturas de egui y mpv.
use eframe::{
    egui::{self, Color32, Pos2, Rect},
    egui_wgpu,
};
use wgpu::util::DeviceExt;
use windows_sys::Win32::{Graphics::Dwm::*, UI::WindowsAndMessaging::*};

pub struct Chrome {
    hwnd: isize,
    composition: bool,
    custom_frame: bool,
    requested: Option<bool>,
    acrylic: bool,
}

impl Chrome {
    pub fn new(cc: &eframe::CreationContext<'_>, custom_frame: bool, composition: bool) -> Self {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let hwnd = match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(win)) => win.hwnd.get(),
            _ => 0,
        };
        let chrome = Self {
            hwnd,
            composition,
            custom_frame,
            requested: None,
            acrylic: false,
        };
        if hwnd != 0 {
            chrome.set(DWMWA_TRANSITIONS_FORCEDISABLED, 1);
            chrome.set(DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
            if composition {
                // DirectComposition ya presenta el contenido, sin un segundo fondo de Windows.
                unsafe {
                    let style = GetWindowLongW(hwnd as _, GWL_EXSTYLE);
                    SetWindowLongW(
                        hwnd as _,
                        GWL_EXSTYLE,
                        style | WS_EX_NOREDIRECTIONBITMAP as i32,
                    );
                }
            }
        }
        chrome
    }

    fn set(&self, attr: i32, value: i32) -> bool {
        unsafe {
            DwmSetWindowAttribute(
                self.hwnd as _,
                attr as u32,
                std::ptr::from_ref(&value).cast(),
                4,
            ) >= 0
        }
    }

    pub fn hide(&self) {
        if self.hwnd != 0 {
            unsafe {
                ShowWindow(self.hwnd as _, SW_HIDE);
            }
        }
    }

    pub fn background(&self, solid: Color32) -> Color32 {
        if self.acrylic {
            Color32::from_rgba_premultiplied(12, 13, 15, 145)
        } else {
            solid
        }
    }

    pub fn sync(&mut self, ui: &egui::Ui, custom_frame: bool, enabled: bool) {
        use windows_sys::Win32::UI::Controls::MARGINS;
        let frame_changed = self.custom_frame != custom_frame;
        if frame_changed {
            self.custom_frame = custom_frame;
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Decorations(!custom_frame));
            ui.ctx().request_repaint();
        }
        if self.hwnd == 0 {
            return;
        }
        let hwnd = self.hwnd as _;
        // winit reescribe los estilos al cambiar el marco o maximizar. Sin
        // WS_EX_NOREDIRECTIONBITMAP se ve el fondo anterior con su título.
        let mut enabled = enabled && self.composition && !frame_changed;
        let mut refresh = false;
        if enabled {
            unsafe {
                let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                if style & WS_EX_NOREDIRECTIONBITMAP == 0 {
                    SetWindowLongW(hwnd, GWL_EXSTYLE, (style | WS_EX_NOREDIRECTIONBITMAP) as i32);
                    enabled = (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP) != 0;
                    refresh = enabled;
                    self.requested = None;
                }
            }
        }
        // winit conserva WS_CAPTION incluso sin decoraciones y puede volver a
        // aplicarlo al maximizar. Con el marco extendido DWM dibuja otra botonera.
        // Mantener el borde de redimensionado y los estilos de minimizar/maximizar.
        if !ui.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
            unsafe {
                let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
                let caption = WS_CAPTION | WS_SYSMENU;
                let wanted = if custom_frame {
                    style & !caption
                } else {
                    style | caption
                };
                if style != 0 && style != wanted {
                    SetWindowLongW(hwnd, GWL_STYLE, wanted as i32);
                    refresh = true;
                }
            }
        }
        if refresh {
            unsafe {
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                );
            }
        }
        if self.requested == Some(enabled) {
            return;
        }
        self.requested = Some(enabled);
        self.acrylic = false;
        if enabled {
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            if self.set(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW)
                && unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) } >= 0
            {
                self.acrylic = true;
                return;
            }
        }
        self.set(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
        unsafe {
            DwmExtendFrameIntoClientArea(hwnd, &MARGINS::default());
        }
    }
}

// Solo se consulta en el hilo de preferencias. El visor no cambia la configuración del sistema.
pub fn allowed() -> bool {
    use windows_sys::{
        Win32::{
            System::Registry::*,
            UI::{
                Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
                WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW},
            },
        },
        w,
    };
    let mut hc = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let mut transparency = 1u32;
    let mut bytes = 4;
    unsafe {
        if SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            std::ptr::from_mut(&mut hc).cast(),
            0,
        ) != 0
            && hc.dwFlags & HCF_HIGHCONTRASTON != 0
        {
            return false;
        }
        let rc = RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            std::ptr::from_mut(&mut transparency).cast(),
            &mut bytes,
        );
        rc != 0 || transparency != 0
    }
}
// Una muestra de 8 x 8 antes de soltar los píxeles. El video conserva un tono
// estable para que el texto no parpadee entre escenas.
pub fn bright(image: &egui::ColorImage) -> bool {
    let [w, h] = image.resolution();
    if w == 0 || h == 0 {
        return false;
    }
    let mut total = 0u32;
    for y in 0..8 {
        for x in 0..8 {
            let pixel = image.pixels()[((2 * y + 1) * h / 16) * w + (2 * x + 1) * w / 16];
            total +=
                54 * u32::from(pixel.r()) + 183 * u32::from(pixel.g()) + 19 * u32::from(pixel.b());
        }
    }
    total > 64 * 256 * 159
}

fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::include_wgsl!("hyperglass.wgsl"));
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("HyperGlass"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: None,
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: None,
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[derive(Default)]
pub struct Glass {
    pub bright: bool,
    pub solid: bool,
    pipeline: Option<wgpu::RenderPipeline>,
    sampler: Option<wgpu::Sampler>,
    pub layer: Option<Layer>,
}
impl Glass {
    pub fn reset(&mut self) {
        self.bright = false;
        self.layer = None;
    }
    pub fn update(
        &mut self,
        ui: &egui::Ui,
        gpu: &egui_wgpu::RenderState,
        texture: &wgpu::Texture,
        frame: Rect,
        rotation: u32,
        flip: bool,
    ) {
        let angle = rotation as f32 * std::f32::consts::FRAC_PI_2;
        let scale = ui.ctx().pixels_per_point();
        let pointer = ui.input(|i| i.pointer.hover_pos());
        if let Some(layer) = &mut self.layer
            && layer.view.texture() == texture
        {
            layer.frame = frame;
            layer.angle = angle;
            layer.flip = flip;
            layer.scale = scale;
            layer.bright = self.bright;
            layer.pointer = pointer;
            layer.next = 0;
            return;
        }
        let pipeline = self
            .pipeline
            .get_or_insert_with(|| pipeline(&gpu.device, gpu.target_format));
        self.layer = Some(Layer {
            pipeline: pipeline.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            slots: Vec::new(),
            next: 0,
            view: texture.create_view(&Default::default()),
            sampler: self
                .sampler
                .get_or_insert_with(|| {
                    gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                        mag_filter: wgpu::FilterMode::Linear,
                        min_filter: wgpu::FilterMode::Linear,
                        ..Default::default()
                    })
                })
                .clone(),
            frame,
            angle,
            flip,
            scale,
            bright: self.bright,
            pointer,
        });
    }
}
pub struct Layer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    slots: Vec<Slot>,
    next: usize,
    pipeline: wgpu::RenderPipeline,
    view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    frame: Rect,
    angle: f32,
    flip: bool,
    scale: f32,
    bright: bool,
    pointer: Option<Pos2>,
}
struct Slot {
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    params: [f32; 16],
}
impl Layer {
    pub fn shape(&mut self, r: Rect, radius: f32, opacity: f32) -> egui::Shape {
        let c = r.center();
        let light = (egui::vec2(-0.65, -0.8)
            + self
                .pointer
                .map_or(egui::Vec2::ZERO, |p| (p - c).normalized() * 0.52))
        .normalized();
        let f = self.frame;
        let params = [
            c.x,
            c.y,
            r.width() * 0.5,
            r.height() * 0.5,
            radius,
            self.scale,
            opacity,
            if self.bright { 1. } else { 0. },
            light.x,
            light.y,
            self.angle.cos(),
            self.angle.sin(),
            f.center().x,
            f.center().y,
            if self.flip { -f.width() } else { f.width() },
            f.height(),
        ];
        // Cada panel del mismo pase necesita sus propios parámetros hasta el dibujo.
        if self.next == self.slots.len() {
            self.slots.push(self.slot(params));
        }
        let slot = &mut self.slots[self.next];
        self.next += 1;
        if slot.params != params {
            self.queue.write_buffer(&slot.uniform, 0, bytemuck::cast_slice(&params));
            slot.params = params;
        }
        egui_wgpu::Callback::new_paint_callback(r, Panel(self.pipeline.clone(), slot.group.clone())).into()
    }
    fn slot(&self, params: [f32; 16]) -> Slot {
        let uniform = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("HyperGlass"),
                contents: bytemuck::cast_slice(&params),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HyperGlass"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform.as_entire_binding(),
                },
            ],
        });
        Slot { uniform, group, params }
    }
}
struct Panel(wgpu::RenderPipeline, wgpu::BindGroup);
impl egui_wgpu::CallbackTrait for Panel {
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        _: &egui_wgpu::CallbackResources,
    ) {
        pass.set_pipeline(&self.0);
        pass.set_bind_group(0, &self.1, &[]);
        pass.draw(0..3, 0..1);
    }
}
#[test]
fn brightness() {
    for (color, expected) in [
        (Color32::WHITE, true),
        (Color32::BLACK, false),
        (Color32::TRANSPARENT, false),
    ] {
        assert_eq!(
            bright(&egui::ColorImage::new([1, 1], vec![color])),
            expected
        );
    }
}
