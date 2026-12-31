//! HyperGlass de RustyFiles adaptado al framebuffer de egui y mpv.
use eframe::{
    egui::{self, Color32, Pos2, Rect},
    glow::{self, HasContext},
};
use std::sync::Arc;

pub const BACKDROP: Color32 = Color32::from_rgba_premultiplied(7, 7, 9, 105);

pub struct Chrome {
    custom_frame: bool,
    requested: Option<bool>,
    acrylic: bool,
}

impl Chrome {
    pub fn new(custom_frame: bool) -> Self {
        Self {
            custom_frame,
            requested: None,
            acrylic: false,
        }
    }

    pub fn sync(
        &mut self,
        ui: &egui::Ui,
        frame: &eframe::Frame,
        custom_frame: bool,
        enabled: bool,
    ) -> bool {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        use windows_sys::Win32::{Graphics::Dwm::*, UI::Controls::MARGINS};
        if self.custom_frame != custom_frame {
            self.custom_frame = custom_frame;
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Decorations(!custom_frame));
            ui.ctx().request_repaint();
        }
        let Ok(handle) = frame.window_handle() else {
            return false;
        };
        let RawWindowHandle::Win32(win) = handle.as_raw() else {
            return false;
        };
        let hwnd = win.hwnd.get() as _;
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
        }
        if self.requested == Some(enabled) {
            return self.acrylic;
        }
        // El HWND pertenece al Frame y se usa únicamente durante esta llamada.
        let set = |attr: i32, value: i32| unsafe {
            DwmSetWindowAttribute(hwnd, attr as u32, std::ptr::from_ref(&value).cast(), 4) >= 0
        };
        self.requested = Some(enabled);
        self.acrylic = false;
        if enabled {
            set(DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            if set(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW)
                && unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) } >= 0
            {
                self.acrylic = true;
                return true;
            }
        }
        set(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_AUTO);
        unsafe {
            DwmExtendFrameIntoClientArea(hwnd, &MARGINS::default());
        }
        false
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
const VERTEX: &str = r#"#version 330 core
void main(){
 vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);
 gl_Position=vec4(p*2.-1.,0.,1.);
}"#;
#[derive(Clone, Copy)]
struct Gpu {
    program: glow::Program,
    texture: glow::Texture,
    vao: glow::VertexArray,
}
impl Gpu {
    fn create(gl: &glow::Context) -> Result<Self, String> {
        // El contexto pertenece a eframe. Los objetos viven hasta on_exit.
        unsafe {
            let program = gl.create_program()?;
            for (kind, source) in [
                (glow::VERTEX_SHADER, VERTEX),
                (glow::FRAGMENT_SHADER, include_str!("hyperglass.frag")),
            ] {
                let shader = match gl.create_shader(kind) {
                    Ok(v) => v,
                    Err(e) => {
                        gl.delete_program(program);
                        return Err(e);
                    }
                };
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    let error = gl.get_shader_info_log(shader);
                    gl.delete_shader(shader);
                    gl.delete_program(program);
                    return Err(error);
                }
                gl.attach_shader(program, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                let error = gl.get_program_info_log(program);
                gl.delete_program(program);
                return Err(error);
            }
            let vao = gl
                .create_vertex_array()
                .inspect_err(|_| gl.delete_program(program))?;
            let texture = gl.create_texture().inspect_err(|_| {
                gl.delete_vertex_array(vao);
                gl.delete_program(program)
            })?;
            let old = gl.get_parameter_texture(glow::TEXTURE_BINDING_2D);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for (key, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, key, v as i32);
            }
            gl.bind_texture(glow::TEXTURE_2D, old);
            Ok(Self {
                program,
                texture,
                vao,
            })
        }
    }
    fn capture(self, ui: &egui::Ui, resize: bool) {
        ui.painter().add(egui::PaintCallback {
            rect: ui.max_rect(),
            callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |info, painter| {
                let [w, h] = info.screen_size_px.map(|v| v as i32);
                let gl = painter.gl();
                unsafe {
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
                    if resize {
                        gl.tex_image_2d(
                            glow::TEXTURE_2D,
                            0,
                            glow::RGBA8 as i32,
                            w,
                            h,
                            0,
                            glow::RGBA,
                            glow::UNSIGNED_BYTE,
                            glow::PixelUnpackData::Slice(None),
                        );
                    }
                    gl.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, 0, 0, w, h);
                    gl.generate_mipmap(glow::TEXTURE_2D);
                    gl.bind_texture(glow::TEXTURE_2D, None);
                }
            })),
        });
    }
}
#[derive(Default)]
pub struct Glass {
    pub bright: bool,
    pub solid: bool,
    failed: bool,
    gpu: Option<Gpu>,
    size: [i32; 2],
    pub layer: Option<Layer>,
}
impl Glass {
    pub fn reset(&mut self) {
        self.bright = false;
        self.layer = None;
    }
    pub fn update(&mut self, ui: &egui::Ui, frame: &mut eframe::Frame, active: bool) {
        self.layer = None;
        if !active || self.failed || self.solid {
            return;
        }
        let Some(gl) = frame.gl() else {
            return;
        };
        if self.gpu.is_none() {
            match Gpu::create(gl) {
                Ok(g) => self.gpu = Some(g),
                Err(e) => {
                    eprintln!("HyperGlass: {e}");
                    self.failed = true;
                    return;
                }
            }
        }
        let pixels = ui.max_rect().size() * ui.ctx().pixels_per_point();
        let size = [pixels.x, pixels.y].map(|x| x.round() as i32);
        if size.iter().any(|&v| v < 1) {
            return;
        }
        if let Some(gpu) = self.gpu {
            gpu.capture(ui, self.size != size);
            self.size = size;
            self.layer = Some(Layer {
                gpu,
                bright: self.bright,
                pointer: ui.input(|i| i.pointer.hover_pos()),
            });
        }
    }
    pub fn shutdown(&mut self, gl: Option<&glow::Context>) {
        if let (Some(g), Some(gl)) = (self.gpu.take(), gl) {
            unsafe {
                gl.delete_texture(g.texture);
                gl.delete_vertex_array(g.vao);
                gl.delete_program(g.program);
            }
        }
    }
}
#[derive(Clone, Copy)]
pub struct Layer {
    gpu: Gpu,
    pub bright: bool,
    pointer: Option<Pos2>,
}
impl Layer {
    pub fn shape(self, r: Rect, radius: f32, opacity: f32) -> egui::Shape {
        let g = self.gpu;
        let c = r.center();
        let light = (egui::vec2(-0.65, -0.8)
            + self
                .pointer
                .map_or(egui::Vec2::ZERO, |p| (p - c).normalized() * 0.52))
        .normalized();
        egui::Shape::Callback(egui::PaintCallback {
            rect: r,
            callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |info, painter| {
                let gl = painter.gl();
                unsafe {
                    gl.use_program(Some(g.program));
                    gl.bind_vertex_array(Some(g.vao));
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(g.texture));
                    let loc = |name| gl.get_uniform_location(g.program, name);
                    gl.uniform_1_i32(loc("scene").as_ref(), 0);
                    gl.uniform_2_f32(
                        loc("screen").as_ref(),
                        info.screen_size_px[0] as f32,
                        info.screen_size_px[1] as f32,
                    );
                    gl.uniform_4_f32(
                        loc("panel").as_ref(),
                        c.x,
                        c.y,
                        r.width() * 0.5,
                        r.height() * 0.5,
                    );
                    gl.uniform_4_f32(
                        loc("style").as_ref(),
                        radius,
                        info.pixels_per_point,
                        opacity,
                        if self.bright { 1. } else { 0. },
                    );
                    gl.uniform_2_f32(loc("light").as_ref(), light.x, light.y);
                    gl.draw_arrays(glow::TRIANGLES, 0, 3);
                    gl.bind_texture(glow::TEXTURE_2D, None);
                }
            })),
        })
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
