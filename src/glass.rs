//! Refracción y desenfoque de la imagen ya compuesta. No hay lecturas de píxeles
//! a la CPU ni programas de sombreado propios. Cada nivel promedia cuatro vecinos.
use eframe::{
    egui::{self, Color32, Pos2, Rect, TextureId, Vec2, epaint::Vertex},
    glow::{self, HasContext},
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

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
pub fn button(p: &egui::Painter, r: Rect, fill: Color32, pressed: bool, alpha: f32) {
    let r = if pressed { r.shrink(1.5) } else { r };
    let radius = r.height() * 0.5;
    p.rect_filled(r, radius, fill);
    p.rect_stroke(
        r,
        radius,
        egui::Stroke::new(1., Color32::from_white_alpha((64. * alpha) as u8)),
        egui::StrokeKind::Inside,
    );
    let y = if pressed {
        r.bottom() - 1.
    } else {
        r.top() + 1.
    };
    if r.width() > 2. * radius {
        p.line_segment(
            [
                egui::pos2(r.left() + radius, y),
                egui::pos2(r.right() - radius, y),
            ],
            egui::Stroke::new(1., Color32::from_white_alpha((98. * alpha) as u8)),
        );
    }
}

#[derive(Clone, Copy)]
struct Level {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    size: [i32; 2],
}
const OUTPUT: usize = 1;
struct Pyramid {
    levels: Vec<Level>,
    screen: [i32; 2],
    id: TextureId,
    edge: TextureId,
}
fn sizes([mut w, mut h]: [i32; 2]) -> [[i32; 2]; 6] {
    std::array::from_fn(|_| {
        w = (w + 1) / 2;
        h = (h + 1) / 2;
        [w, h]
    })
}
impl Pyramid {
    fn create(frame: &mut eframe::Frame, screen: [i32; 2]) -> Option<Self> {
        let gl = frame.gl()?.clone();
        let mut levels = Vec::new();
        // La ventana principal de Glow mantiene activo su contexto en el hilo de UI.
        unsafe {
            let previous = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
            let bound = gl.get_parameter_texture(glow::TEXTURE_BINDING_2D);
            let dimensions = sizes(screen);
            for &size in &dimensions {
                let Ok(fbo) = gl.create_framebuffer() else {
                    break;
                };
                let Ok(tex) = gl.create_texture() else {
                    gl.delete_framebuffer(fbo);
                    break;
                };
                gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                for (param, v) in [
                    (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                    (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                    (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                    (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                ] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, param, v as i32);
                }
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGB8 as i32,
                    size[0],
                    size[1],
                    0,
                    glow::RGB,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(fbo));
                gl.framebuffer_texture_2d(
                    glow::DRAW_FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(tex),
                    0,
                );
                if gl.check_framebuffer_status(glow::DRAW_FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE
                {
                    gl.delete_texture(tex);
                    gl.delete_framebuffer(fbo);
                    break;
                }
                levels.push(Level { fbo, tex, size });
            }
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, previous);
            gl.bind_texture(glow::TEXTURE_2D, bound);
            if levels.len() != dimensions.len() {
                for l in levels {
                    gl.delete_texture(l.tex);
                    gl.delete_framebuffer(l.fbo);
                }
                return None;
            }
        }
        let id = frame.register_native_glow_texture(levels[OUTPUT].tex);
        let edge = frame.register_native_glow_texture(levels[0].tex);
        Some(Self {
            levels,
            screen,
            id,
            edge,
        })
    }
    fn release(self, gl: &glow::Context) {
        for (i, l) in self.levels.into_iter().enumerate() {
            // eframe es propietario de la textura registrada, incluso al redimensionar.
            unsafe {
                gl.delete_framebuffer(l.fbo);
                if i > OUTPUT {
                    gl.delete_texture(l.tex)
                }
            }
        }
    }
    fn enqueue(&self, ui: &egui::Ui) {
        let depth = if ui.ctx().pixels_per_point() >= 1.5 {
            6
        } else {
            5
        };
        let levels = self.levels[..depth].to_vec();
        ui.painter().add(egui::PaintCallback {
            rect: ui.max_rect(),
            callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |info, painter| {
                let gl = painter.gl();
                let base = painter.intermediate_fbo();
                let mut src = base;
                let mut size = info.screen_size_px.map(|v| v as i32);
                // Captura después de la foto o mpv y antes de cualquier texto. Una sola
                // pirámide por cuadro abastece todas las superficies de vidrio visibles.
                unsafe {
                    gl.disable(glow::SCISSOR_TEST);
                    for dst in levels
                        .iter()
                        .chain(levels[OUTPUT..levels.len() - 1].iter().rev())
                    {
                        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, src);
                        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(dst.fbo));
                        gl.blit_framebuffer(
                            0,
                            0,
                            size[0],
                            size[1],
                            0,
                            0,
                            dst.size[0],
                            dst.size[1],
                            glow::COLOR_BUFFER_BIT,
                            glow::LINEAR,
                        );
                        size = dst.size;
                        src = Some(dst.fbo);
                    }
                    gl.bind_framebuffer(glow::FRAMEBUFFER, base);
                    gl.enable(glow::SCISSOR_TEST);
                }
            })),
        });
    }
}
#[derive(Default)]
pub struct Glass {
    pub bright: bool,
    pub solid: bool,
    pyramid: Option<Pyramid>,
    ready: Option<Instant>,
    failed: bool,
    pub layer: Option<Layer>,
}
impl Glass {
    pub fn reset(&mut self) {
        self.bright = false;
        self.ready = None;
        self.layer = None;
    }
    pub fn visible(&mut self) {
        self.ready.get_or_insert_with(Instant::now);
    }
    pub fn update(&mut self, ui: &egui::Ui, frame: &mut eframe::Frame, active: bool) {
        self.layer = None;
        if !active || self.failed || self.solid {
            return;
        }
        let Some(ready) = self.ready else { return };
        let delay = Duration::from_millis(80).saturating_sub(ready.elapsed());
        if !delay.is_zero() {
            ui.ctx().request_repaint_after(delay);
            return;
        }
        let screen = ui.max_rect();
        let scale = ui.ctx().pixels_per_point();
        let size = [
            (screen.width() * scale).round() as i32,
            (screen.height() * scale).round() as i32,
        ];
        if size[0] < 2 || size[1] < 2 {
            return;
        }
        if self.pyramid.is_none() {
            self.pyramid = Pyramid::create(frame, size);
            self.failed = self.pyramid.is_none();
        }
        if let Some(chain) = &mut self.pyramid {
            if chain.screen != size {
                let Some(gl) = frame.gl() else { return };
                let previous = unsafe { gl.get_parameter_texture(glow::TEXTURE_BINDING_2D) };
                let levels = sizes(size);
                for (l, dim) in chain.levels.iter_mut().zip(levels) {
                    if l.size == dim {
                        continue;
                    }
                    unsafe {
                        gl.bind_texture(glow::TEXTURE_2D, Some(l.tex));
                        gl.tex_image_2d(
                            glow::TEXTURE_2D,
                            0,
                            glow::RGB8 as i32,
                            dim[0],
                            dim[1],
                            0,
                            glow::RGB,
                            glow::UNSIGNED_BYTE,
                            glow::PixelUnpackData::Slice(None),
                        );
                    }
                    l.size = dim;
                }
                unsafe {
                    gl.bind_texture(glow::TEXTURE_2D, previous);
                }
                chain.screen = size;
            }
            chain.enqueue(ui);
            self.layer = Some(Layer {
                screen,
                id: chain.id,
                edge: chain.edge,
                bright: self.bright,
                pointer: ui.input(|i| i.pointer.hover_pos()),
            });
        }
    }
    pub fn shutdown(&mut self, gl: Option<&glow::Context>) {
        if let (Some(p), Some(gl)) = (self.pyramid.take(), gl) {
            p.release(gl);
        }
    }
}
#[derive(Clone, Copy)]
pub struct Layer {
    pub bright: bool,
    pointer: Option<Pos2>,
    screen: Rect,
    id: TextureId,
    edge: TextureId,
}
impl Layer {
    fn uv(self, p: Pos2) -> Pos2 {
        let t = (p - self.screen.min) / self.screen.size();
        egui::pos2(t.x, 1. - t.y)
    }
    pub fn shape(self, r: Rect, radius: f32, opacity: f32) -> egui::Shape {
        let mut lens = egui::Mesh::with_texture(self.id);
        let mut rim = egui::Mesh::with_texture(self.edge);
        let mut light = egui::Mesh::default();
        let radius = radius.min(r.width().min(r.height()) * 0.5);
        let corners = r.shrink(radius);
        let count = 80u32;
        let color = Color32::WHITE.gamma_multiply(opacity);
        lens.vertices.push(Vertex {
            pos: r.center(),
            uv: self.uv(r.center()),
            color,
        });
        let centers = [
            corners.right_bottom(),
            corners.left_bottom(),
            corners.left_top(),
            corners.right_top(),
        ];
        let source = self.pointer.unwrap_or(r.left_top());
        // La primera textura conserva el detalle óptico del borde. El centro usa
        // la pirámide desenfocada. Los anillos comparten normales y posiciones.
        let mut contour = Vec::with_capacity(count as usize);
        for j in 0..count {
            let corner = (j / 20) as usize;
            let k = j % 20;
            let a = (corner as f32 + k.min(11) as f32 / 11.) * std::f32::consts::FRAC_PI_2;
            let n = Vec2::angled(a);
            let origin =
                centers[corner].lerp(centers[(corner + 1) % 4], k.saturating_sub(11) as f32 / 9.);
            let pos = origin + n * radius;
            let d = source - pos;
            let direct = n.dot(egui::vec2(-0.56, -0.83));
            let strength = 0.11
                + 0.53 * direct.max(0.).powi(3)
                + 0.28 * (-direct).max(0.).powi(5)
                + 0.48 / (1. + d.length_sq() / 7200.);
            contour.push((pos, n, strength.min(1.)));
        }
        for (ring, (inset, bend, clarity, glint)) in [
            (9., 0., 0., 0.),
            (5., 1., 0.15, 0.035),
            (2., 6., 0.57, 0.16),
            (0.8, 12., 0.82, 0.85),
            (0., 17., 0.45, 0.34),
        ]
        .into_iter()
        .enumerate()
        {
            for (j, &(outer, n, shine)) in contour.iter().enumerate() {
                let pos = outer - n * inset;
                lens.vertices.push(Vertex {
                    pos,
                    uv: self.uv(pos - n * bend),
                    color,
                });
                rim.vertices.push(Vertex {
                    pos,
                    uv: self.uv(pos - n * bend),
                    color: Color32::WHITE.gamma_multiply(clarity * opacity),
                });
                light.colored_vertex(
                    pos,
                    Color32::from_white_alpha((255. * opacity * glint * shine) as u8),
                );
                let i = ring as u32 * count + j as u32;
                let k = ring as u32 * count + (j as u32 + 1) % count;
                if ring == 0 {
                    lens.add_triangle(0, i + 1, k + 1);
                } else {
                    for [x, y, z] in [[i - count, i, k], [i - count, k, k - count]] {
                        lens.add_triangle(x + 1, y + 1, z + 1);
                        rim.add_triangle(x, y, z);
                        light.add_triangle(x, y, z);
                    }
                }
            }
        }
        let wash = if self.bright {
            Color32::from_rgba_unmultiplied(245, 249, 255, (161. * opacity) as u8)
        } else {
            Color32::from_rgba_unmultiplied(13, 19, 32, (151. * opacity) as u8)
        };
        egui::Shape::Vec(vec![
            lens.into(),
            egui::Shape::rect_filled(r, radius, wash),
            rim.into(),
            light.into(),
            egui::Shape::rect_stroke(
                r,
                radius,
                egui::Stroke::new(0.8, Color32::from_white_alpha((73. * opacity) as u8)),
                egui::StrokeKind::Inside,
            ),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brightness() {
        for (c, result) in [
            (Color32::WHITE, true),
            (Color32::BLACK, false),
            (Color32::TRANSPARENT, false),
        ] {
            assert_eq!(bright(&egui::ColorImage::new([1, 1], vec![c])), result);
        }
    }
    #[test]
    fn odd_and_tiny_frames() {
        assert_eq!(sizes([961, 601])[OUTPUT], [241, 151]);
        assert_eq!(sizes([2, 1]), [[1, 1]; 6]);
    }
    #[test]
    fn lens_preserves_center_and_flips_gl_y() {
        let screen = Rect::from_min_size(egui::pos2(0., 0.), egui::vec2(960., 600.));
        let layer = Layer {
            screen,
            id: TextureId::User(42),
            edge: TextureId::User(43),
            bright: false,
            pointer: None,
        };
        let panel = Rect::from_center_size(egui::pos2(480., 150.), egui::vec2(360., 52.));
        let egui::Shape::Vec(parts) = layer.shape(panel, 20., 1.) else {
            panic!()
        };
        let egui::Shape::Mesh(lens) = &parts[0] else {
            panic!()
        };
        for part in &parts {
            if let egui::Shape::Mesh(m) = part {
                assert!(m.is_valid());
            }
        }
        assert!(lens.is_valid());
        assert_eq!(lens.vertices[0].uv, egui::pos2(0.5, 0.75));
        assert!(
            lens.vertices
                .iter()
                .all(|v| panel.contains(v.pos) && v.uv.is_finite())
        );
    }
}
