use super::*;
use egui::{Color32 as Color, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use std::time::Duration;

pub const COLORS: [Color; 7] = [
    Color::from_rgb(234, 88, 12),
    Color::from_rgb(138, 196, 255),
    Color::from_rgb(198, 166, 255),
    Color::from_rgb(255, 156, 178),
    Color::from_rgb(255, 200, 118),
    Color::from_rgb(199, 235, 133),
    Color::WHITE,
];
pub struct Hud {
    last: Instant,
    pub hidden: bool,
    pub flip: bool,
    info: bool,
    pinned: bool,
    menu: Option<Menu>,
    speed: usize,
    repeat: bool,
    favorites: Vec<PathBuf>,
    history: Vec<(PathBuf, String, Vec<u8>)>,
    previews: Vec<Option<egui::TextureHandle>>,
    toast: Option<(Instant, String)>,
    pub tint: usize,
}
pub fn hit(rect: Rect, p: Pos2) -> bool {
    p.y < rect.top() + 72.
        || p.y > rect.bottom() - 110.
        || ((p.y - rect.center().y).abs() < 48.
            && (p.x < rect.left() + 78. || p.x > rect.right() - 78.))
}
impl Hud {
    pub fn new() -> Self {
        Self {
            last: Instant::now(),
            tint: 0,
            hidden: false,
            flip: false,
            info: false,
            pinned: false,
            menu: None,
            speed: 1,
            repeat: false,
            favorites: std::fs::read(local().join("favoritos.json"))
                .ok()
                .and_then(|s| serde_json::from_slice(&s).ok())
                .unwrap_or_default(),
            history: std::fs::read(local().join("recent.json"))
                .ok()
                .and_then(|s| serde_json::from_slice(&s).ok())
                .unwrap_or_default(),
            previews: vec![],
            toast: None,
        }
    }
    pub fn show(&mut self) {
        self.last = Instant::now();
    }
    pub fn opacity(&mut self, ui: &Ui, seconds: u64) -> f32 {
        if ui.input(|i| {
            i.pointer.delta() != Vec2::ZERO
                || i.pointer.any_down()
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Key { .. }
                            | egui::Event::MouseWheel { .. }
                            | egui::Event::PointerMoved(_)
                    )
                })
        }) {
            self.show()
        }
        if seconds == 0 {
            return 1.;
        }
        let elapsed = self.last.elapsed();
        if elapsed < Duration::from_secs(seconds) {
            ui.ctx()
                .request_repaint_after(Duration::from_secs(seconds) - elapsed);
            return 1.;
        }
        let alpha = (1. - (elapsed.as_secs_f32() - seconds as f32) / 0.15).max(0.);
        if alpha > 0. {
            ui.ctx().request_repaint();
        }
        alpha
    }
}

use egui::{Align2 as A, FontData, FontDefinitions, FontFamily};
use settings::Theme;
use video::Action;
pub const PRIMARY: Color = Color::from_rgb(194, 65, 12);
const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
const SPEEDS: [f64; 5] = [0.5, 1., 1.25, 1.5, 2.];
#[derive(Clone, Copy)]
enum Menu {
    Main,
    Context(Pos2),
    Recent,
    Volume,
    Delete,
}
pub fn fonts(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    for (name, family, data) in [
        (
            "Inter",
            FontFamily::Proportional,
            include_bytes!("../fonts/normal.ttf").as_slice(),
        ),
        (
            "bold",
            FontFamily::Name("bold".into()),
            include_bytes!("../fonts/bold.ttf").as_slice(),
        ),
        (
            "icon",
            FontFamily::Name("icon".into()),
            include_bytes!("../fonts/icons.ttf").as_slice(),
        ),
        (
            "IBM",
            FontFamily::Monospace,
            include_bytes!("../fonts/mono.ttf").as_slice(),
        ),
    ] {
        f.font_data
            .insert(name.into(), FontData::from_static(data).into());
        f.families.entry(family).or_default().insert(0, name.into());
    }
    ctx.set_fonts(f);
}
pub fn glyph(ui: &Ui, c: Pos2, s: &str, size: f32, col: Color) {
    ui.painter().text(
        c,
        A::CENTER_CENTER,
        s,
        FontId::new(size, FontFamily::Name("icon".into())),
        col,
    );
}
pub fn bold(ui: &Ui, c: Pos2, a: A, s: &str, size: f32, col: Color) {
    ui.painter().text(
        c,
        a,
        s,
        FontId::new(size, FontFamily::Name("bold".into())),
        col,
    );
}
fn mono(ui: &Ui, c: Pos2, a: A, s: &str, col: Color) {
    ui.painter().text(c, a, s, FontId::monospace(12.), col);
}
fn label(ui: &Ui, c: Pos2, a: A, s: &str, size: f32, col: Color) {
    ui.painter().text(c, a, s, FontId::proportional(size), col);
}
fn clipped(ui: &Ui, r: Rect, s: &str, col: Color) {
    let mut job =
        egui::text::LayoutJob::simple_singleline(s.to_owned(), FontId::proportional(13.), col);
    job.wrap.max_width = r.width().max(1.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let g = ui.painter().layout_job(job);
    ui.painter()
        .galley(r.left_center() - vec2(0., g.size().y / 2.), g, col);
}
fn box_at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_center_size(pos2(x, y), vec2(w, h))
}
fn click(ui: &Ui, r: Rect, id: &str) -> egui::Response {
    ui.interact(r, ui.scope_id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn resize_window(ui: &Ui, r: Rect) {
    use egui::{CursorIcon as C, viewport::ResizeDirection as D};
    let Some(pos) = ui.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let (edge, cursor) = match (
        pos.x < r.left() + 5.,
        pos.x > r.right() - 5.,
        pos.y < r.top() + 5.,
        pos.y > r.bottom() - 5.,
    ) {
        (true, _, true, _) => (D::NorthWest, C::ResizeNwSe),
        (true, _, _, true) => (D::SouthWest, C::ResizeNeSw),
        (_, true, true, _) => (D::NorthEast, C::ResizeNeSw),
        (_, true, _, true) => (D::SouthEast, C::ResizeNwSe),
        (true, ..) => (D::West, C::ResizeHorizontal),
        (_, true, ..) => (D::East, C::ResizeHorizontal),
        (_, _, true, _) => (D::North, C::ResizeVertical),
        (_, _, _, true) => (D::South, C::ResizeVertical),
        _ => return,
    };
    ui.ctx().set_cursor_icon(cursor);
    if ui.input(|i| i.pointer.primary_pressed()) {
        ui.ctx().send_viewport_cmd(Cmd::BeginResize(edge));
    }
}

pub fn caption(ui: &Ui, r: Rect, ink: Color, start: f32, drag_end: f32) {
    let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    let drag = ui.interact(
        Rect::from_min_max(
            r.min + vec2(start, 5.),
            pos2(drag_end.max(r.left() + start), r.top() + 48.),
        ),
        ui.scope_id().with("caption"),
        Sense::click_and_drag(),
    );
    if drag.double_clicked() {
        ui.ctx().send_viewport_cmd(Cmd::Maximized(!maximized));
    } else if drag.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(Cmd::StartDrag);
    }
    let p = ui.painter();
    for (i, (name, action)) in [
        ("Minimizar", Cmd::Minimized(true)),
        (
            if maximized { "Restaurar" } else { "Maximizar" },
            Cmd::Maximized(!maximized),
        ),
        ("Cerrar", Cmd::Close),
    ]
    .into_iter()
    .enumerate()
    {
        let b = box_at(r.right() - 112. + 42. * i as f32, r.top() + 26., 40., 32.);
        let res = click(ui, b, name).on_hover_text(name);
        let red = i == 2 && res.hovered();
        if res.hovered() {
            p.rect_filled(
                b,
                8,
                if red {
                    Color::from_rgb(205, 44, 56)
                } else {
                    ink.gamma_multiply(0.11)
                },
            );
        }
        let stroke = Stroke::new(1.25, if red { Color::WHITE } else { ink });
        let c = b.center();
        let square = Rect::from_center_size(c, Vec2::splat(10.));
        match i {
            0 => {
                p.line_segment([c - vec2(5., 0.), c + vec2(5., 0.)], stroke);
            }
            1 => {
                let mut front = square;
                if maximized {
                    front =
                        Rect::from_min_max(square.min + vec2(0., 2.5), square.max - vec2(2.5, 0.));
                    p.line(
                        vec![
                            square.left_top() + vec2(2.5, 1.),
                            square.left_top() + vec2(2.5, 0.),
                            square.right_top(),
                            square.right_bottom() - vec2(0., 2.5),
                            square.right_bottom() - vec2(1., 2.5),
                        ],
                        stroke,
                    );
                }
                p.rect_stroke(front, 1, stroke, egui::StrokeKind::Middle);
            }
            _ => {
                p.line_segment([square.left_top(), square.right_bottom()], stroke);
                p.line_segment([square.right_top(), square.left_bottom()], stroke);
            }
        }
        if res.clicked() {
            ui.ctx().send_viewport_cmd(action);
        }
    }
    if !maximized {
        resize_window(ui, r);
    }
}

fn shadow(ui: &Ui, r: Rect, radius: u8) {
    ui.painter().add(
        egui::epaint::Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: Color::from_black_alpha(90),
        }
        .as_shape(r, radius),
    );
}
fn clock(t: f64) -> String {
    let n = t as u64;
    format!("{:02}:{:02}", n / 60, n % 60)
}
pub fn stage(r: Rect, full: bool) -> Rect {
    if full || r.height() < 380. || r.width() < 500. {
        return r;
    }
    let mut s = r.shrink2(vec2(
        (r.width() * 0.10).max(60.),
        if r.height() < 430. { 76. } else { 108. },
    ));
    s.max.y -= 24.;
    s
}
pub fn mask(ui: &Ui, r: Rect, bg: Color) {
    // Redondear el marco de mpv sin tocar los píxeles del archivo.
    for sign in [vec2(1., 1.), vec2(-1., 1.), vec2(1., -1.), vec2(-1., -1.)] {
        let corner = r.center() + r.size() * sign * 0.5;
        let center = corner - sign * 8.;
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(corner + sign * 2., bg);
        for i in 0..=12 {
            let edge =
                center + Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_2 / 12.) * sign * 8.;
            mesh.colored_vertex(edge, bg);
            if i > 0 {
                mesh.add_triangle(0, i, i + 1);
            }
        }
        ui.painter().add(mesh);
    }
    let v = ui.max_rect();
    for (a, b) in [
        (v.min, pos2(v.right(), r.top())),
        (pos2(v.left(), r.bottom()), v.max),
        (v.min, pos2(r.left(), v.bottom())),
        (pos2(r.right(), v.top()), v.max),
    ] {
        ui.painter().rect_filled(Rect::from_min_max(a, b), 0, bg);
    }
}
pub fn thumbnail(im: &egui::ColorImage) -> Vec<u8> {
    let [w, h] = im.resolution();
    let scale = (w as f32 / 64.).min(h as f32 / 48.);
    let mut out = Vec::with_capacity(64 * 48 * 4);
    for y in 0..48 {
        for x in 0..64 {
            let i = ((w as f32 / 2. + (x as f32 - 32.) * scale) as usize).min(w - 1);
            let j = ((h as f32 / 2. + (y as f32 - 24.) * scale) as usize).min(h - 1);
            out.extend(im.pixels()[j * w + i].to_array());
        }
    }
    out
}
pub fn copy_image(path: &std::path::Path, bus: &Bus) {
    match photo::load(path, [16384, 16384], |_| false) {
        Ok(d) if !d.frames.is_empty() => {
            bus.1.copy_image((*d.frames[0].0).clone());
            bus.send(Event::Notice("Imagen copiada".into()));
        }
        _ => bus.send(Event::Notice("No se pudo copiar la imagen".into())),
    }
}
impl Hud {
    pub fn reset(&mut self) {
        self.hidden = false;
        self.flip = false;
        self.menu = None;
        self.info = false;
        self.speed = 1;
        self.repeat = false;
        self.toast = None;
    }
    pub fn has_menu(&self) -> bool {
        self.menu.is_some()
    }
    pub fn blocked(&self) -> bool {
        self.menu.is_some() || self.info
    }
    pub fn notice(&mut self, s: String) {
        self.show();
        self.toast = Some((Instant::now(), s));
    }
    pub fn set_thumbnail(&mut self, data: Vec<u8>) {
        if let Some(item) = self.history.first_mut() {
            item.2 = data;
            self.save_history();
        }
    }
    fn favorite(&mut self, path: &PathBuf) {
        if self.favorites.contains(path) {
            self.favorites.retain(|p| p != path);
        } else {
            self.favorites.insert(0, path.clone());
        }
        if let Ok(json) = serde_json::to_vec(&self.favorites) {
            let _ = std::fs::write(local().join("favoritos.json"), json);
        }
    }
    fn save_history(&mut self) {
        self.previews.clear();
        if let Ok(json) = serde_json::to_vec(&self.history) {
            let _ = std::fs::write(local().join("recent.json"), json);
        }
    }
}
impl App {
    pub fn remember(&mut self, thumb: Vec<u8>) {
        let Some(path) = self.path.clone() else {
            return;
        };
        let [w, h] = if self.is_video {
            self.video.state.size
        } else {
            self.meta.size
        };
        if self.settings.options.resize
            && !self.full
            && w > 0
            && h > 0
            && !self
                .bus
                .1
                .input(|i| i.viewport().maximized.unwrap_or_default())
        {
            let extent = self
                .bus
                .1
                .input(|i| i.viewport().monitor_size)
                .unwrap_or(vec2(1280., 800.))
                * 0.8;
            let size = vec2(w as f32, h as f32);
            let fit = (extent / size).min_elem().min(1.);
            self.bus.1.send_viewport_cmd(Cmd::InnerSize(
                (size * fit + vec2(100., 140.))
                    .min(extent)
                    .max(vec2(480., 360.)),
            ));
        }
        let kind = if self.is_video {
            clock(self.video.state.duration)
        } else {
            args::extension(&path).to_uppercase()
        };
        self.hud.history.retain(|e| e.0 != path);
        self.hud
            .history
            .insert(0, (path, format!("{w} × {h} · {kind}"), thumb));
        self.hud.history.truncate(6);
        self.hud.save_history();
    }
    pub fn home(&mut self) {
        self.request += 1;
        if self.is_video {
            self.video.open(None, self.request);
        }
        self.path = None;
        self.is_video = false;
        self.tex = None;
        self.base = None;
        self.detail = None;
        self.folder.clear();
        self.error.clear();
        self.hud.reset();
        self.bus.1.send_viewport_cmd(Cmd::Title("RVisor".into()));
    }
    fn settings_page(&mut self, tab: usize) {
        self.hud.menu = None;
        self.settings.tab = tab;
        self.settings.open = true;
        self.settings.error.clear();
        let _ = self.log.send("inicio?".into());
    }
    fn surface(&self, ui: &Ui, r: Rect, radius: f32, col: Color, opacity: f32) {
        if let Some(layer) = self.glass.layer {
            ui.painter().add(layer.shape(r, radius, opacity));
        } else {
            ui.painter().rect_filled(r, radius, col);
        }
    }
    fn floating(&self, ui: &Ui, r: Rect, col: Color) {
        shadow(ui, r, 12);
        ui.painter().rect_filled(r, 12, col);
        if self.settings.theme == settings::Theme::Glass {
            ui.painter().rect_stroke(
                r,
                12,
                Stroke::new(1., self.settings.theme.edge()),
                egui::StrokeKind::Inside,
            );
        }
    }
    pub fn welcome(&mut self, ui: &Ui) {
        let r = ui.max_rect();
        let p = ui.painter();
        let t = self.settings.theme;
        let ink = t.ink();
        let muted = t.muted();
        let compact = r.height() < 420.;
        let narrow = r.width() < 590.;
        let w = (r.width() - 40.).min(672.);
        let x = r.center().x - w / 2.;
        let y = r.center().y
            - if compact {
                12.
            } else if r.height() < 500. {
                48.
            } else {
                26.
            };
        bold(
            ui,
            r.min + vec2(52., 26.),
            A::LEFT_CENTER,
            "RVisor",
            14.,
            ink,
        );
        egui::Image::new(&self.logo).paint_at(ui, box_at(30., 26., 26., 26.));
        if r.width() >= 400. {
            mono(ui, r.min + vec2(109., 26.), A::LEFT_CENTER, VERSION, muted);
        }
        let gear = r.right() - if self.full { 34. } else { 168. };
        let update = self
            .settings
            .update
            .available()
            .filter(|_| r.width() >= 540.)
            .map(|v| format!("Actualizar a {v}"));
        if !self.full {
            caption(
                ui,
                r,
                ink,
                5.,
                gear - if update.is_some() { 178. } else { 20. },
            );
            p.vline(
                gear + 26.,
                17.0..=35.0,
                Stroke::new(1., ink.gamma_multiply(0.18)),
            );
        }
        if self.tool(
            ui,
            box_at(gear, 26., 36., 36.),
            "\u{e429}",
            "Configuración",
            false,
        ) {
            self.settings_page(0);
        }
        if let Some(v) = update {
            let b = box_at(gear - 101., 26., 146., 30.);
            if self.tool(ui, b, &v, "Actualización", false) {
                self.settings_page(4);
            }
        }
        if !compact {
            if r.height() >= 540. {
                egui::Image::new(&self.logo).paint_at(ui, box_at(r.center().x, y - 146., 54., 54.));
            }
            bold(
                ui,
                pos2(r.center().x, y - 80.),
                A::CENTER_CENTER,
                "RVisor",
                36.,
                ink,
            );
            label(
                ui,
                pos2(r.center().x, y - 44.),
                A::CENTER_CENTER,
                "Visor minimalista de fotos, videos y medios para PC.",
                if narrow { 12. } else { 14. },
                muted,
            );
        }
        let gap = if narrow { 8. } else { 16. };
        let cw = (w - gap * 2.) / 3.;
        let h = if compact {
            80.
        } else if narrow {
            110.
        } else {
            134.
        };
        let top = if compact { y - 24. } else { y };
        for (i, (ic, title, hint, key)) in [
            (
                "\u{e2c8}",
                "Abrir archivo",
                "Foto, RAW o video local",
                "Ctrl+O",
            ),
            (
                "\u{e2c4}",
                "Descargar archivo",
                "Desde enlace o URL",
                "Ctrl+D",
            ),
            (
                "\u{e8d4}",
                "Convertir archivo",
                "PNG, JPG, WebP o TIFF",
                "Ctrl+K",
            ),
        ]
        .iter()
        .enumerate()
        {
            let b = Rect::from_min_size(pos2(x + i as f32 * (cw + gap), top), vec2(cw, h));
            let res = click(ui, b, title);
            let fg = if i == 0 { Color::WHITE } else { ink };
            let fill = if i == 0 {
                if res.hovered() { COLORS[0] } else { PRIMARY }
            } else if res.hovered() {
                t.high()
            } else {
                t.surface()
            };
            p.rect_filled(b, 14, fill);
            if i != 0 {
                let edge = if res.hovered() {
                    t.accent(self.hud.tint)
                } else {
                    ink.gamma_multiply(0.13)
                };
                p.rect_stroke(b, 14, Stroke::new(1., edge), egui::StrokeKind::Inside);
            }
            let pad = if narrow { 10. } else { 22. };
            glyph(
                ui,
                b.min + vec2(pad + 10., if compact { 20. } else { 34. }),
                ic,
                22.,
                if i == 0 { fg } else { t.accent(self.hud.tint) },
            );
            if cw > 127. {
                mono(
                    ui,
                    b.right_top() + vec2(-pad, if compact { 20. } else { 34. }),
                    A::RIGHT_CENTER,
                    key,
                    if i == 0 { fg } else { muted },
                );
            }
            let short = cw < 149. || compact;
            label(
                ui,
                b.left_bottom() + vec2(pad, if short { -23. } else { -54. }),
                A::LEFT_CENTER,
                if short {
                    ["Abrir", "Descargar", "Convertir"][i]
                } else {
                    title
                },
                14.,
                fg,
            );
            if !short {
                label(
                    ui,
                    b.left_bottom() + vec2(pad, -32.),
                    A::LEFT_CENTER,
                    hint,
                    if cw < 180. { 11. } else { 12. },
                    if i == 0 { fg } else { muted },
                );
            }
            if res.clicked() {
                match i {
                    0 => self.bus.dialog(),
                    1 => self.downloads.open = true,
                    _ => self.settings_page(2),
                }
            }
        }
        let row = top
            + h
            + if compact {
                16.
            } else if r.height() < 500. {
                22.
            } else {
                36.
            };
        if !self.error.is_empty() {
            clipped(ui, box_at(r.center().x, row, w, 24.), &self.error, muted);
        } else if self.hud.history.is_empty() {
            label(
                ui,
                pos2(r.center().x, row),
                A::CENTER_CENTER,
                "O arrastra un archivo aquí",
                13.,
                muted,
            );
        } else {
            label(
                ui,
                pos2(x, row),
                A::LEFT_CENTER,
                "Abiertos recientemente",
                12.,
                muted,
            );
            if w > 350. {
                label(
                    ui,
                    pos2(x + w, row),
                    A::RIGHT_CENTER,
                    "O arrastra un archivo aquí",
                    12.,
                    muted,
                );
            }
            if row + 70. < r.bottom() {
                let count = if narrow { 1 } else { 2 };
                let width = (w - gap * (count - 1) as f32) / count as f32;
                for (i, (path, desc, data)) in self.hud.history.iter().take(count).enumerate() {
                    let b = Rect::from_min_size(
                        pos2(x + i as f32 * (width + gap), row + 15.),
                        vec2(width, 52.),
                    );
                    let res = click(ui, b, &format!("recent{i}"))
                        .on_hover_text(path.display().to_string());
                    p.rect_filled(b, 8, if res.hovered() { t.high() } else { t.low() });
                    let thumb = box_at(b.left() + 32., b.center().y, 48., 36.);
                    if self.hud.previews.len() <= i {
                        self.hud.previews.push((data.len() == 64 * 48 * 4).then(|| {
                            ui.ctx().load_texture(
                                "miniatura",
                                egui::ColorImage::from_rgba_premultiplied([64, 48], data),
                                Default::default(),
                            )
                        }));
                    }
                    if let Some(tex) = &self.hud.previews[i] {
                        egui::Image::new(tex).corner_radius(5).paint_at(ui, thumb);
                    } else {
                        p.rect_filled(thumb, 5, t.high());
                        glyph(ui, thumb.center(), "\u{e02c}", 20., muted);
                    }
                    clipped(
                        ui,
                        Rect::from_min_size(b.min + vec2(68., 7.), vec2(width - 78., 20.)),
                        &path.file_name().unwrap_or_default().to_string_lossy(),
                        ink,
                    );
                    mono(ui, b.min + vec2(68., 34.), A::LEFT_CENTER, desc, muted);
                    if res.clicked() {
                        self.bus.send(Event::Open(path.clone()));
                    }
                }
            }
        }
        if row + 100. < r.bottom() && !narrow {
            mono(
                ui,
                r.center_bottom() - vec2(0., 20.),
                A::CENTER_CENTER,
                "MP4 · MKV · MOV · WEBM · RAW · PNG · JPG · WEBP · AVIF",
                muted,
            );
        }
    }

    fn tool(&self, ui: &Ui, r: Rect, s: &str, tip: &str, active: bool) -> bool {
        let t = self.settings.theme;
        let res = click(ui, r, tip).on_hover_text(tip);
        if active || res.hovered() {
            ui.painter()
                .rect_filled(r, 8, if active { PRIMARY } else { t.high() });
        }
        let col = if active {
            Color::WHITE
        } else if res.hovered() {
            t.ink()
        } else {
            t.muted()
        };
        if s.chars().next().is_some_and(|c| c >= '\u{e000}') {
            glyph(ui, r.center(), s, 19., col);
        } else {
            label(ui, r.center(), A::CENTER_CENTER, s, 12., col);
        }
        res.clicked()
    }
    fn zoom_by(&mut self, f: f32, r: Rect) {
        if self.is_video {
            self.video.zoom_by(f, r);
        } else if f == 0. {
            self.zoom = None;
            self.offset = Vec2::ZERO;
        } else {
            let z = (self.scale * f).clamp(0.001, 64.);
            self.offset *= z / self.scale;
            self.zoom = Some(z);
        }
    }
    fn capture(&self) {
        let bus = self.bus.clone();
        let tx = self.video.sender();
        thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name("Fotograma.png")
                .add_filter("PNG", &["png"])
                .save_file()
            {
                if tx.send(Action::Capture(path, false)).is_err() {
                    bus.send(Event::Notice("Video no disponible".into()));
                }
            }
        });
    }
    fn copy(&self) {
        if self.is_video {
            self.video.send(Action::Capture(
                local().join(format!("frame-{}.png", self.request)),
                true,
            ));
        } else if let Some(path) = self.path.clone() {
            let bus = self.bus.clone();
            thread::spawn(move || copy_image(&path, &bus));
        }
    }
    fn hidden_click(&self, ui: &Ui) -> bool {
        self.hud.hidden && ui.input(|i| i.pointer.primary_clicked())
    }
    pub fn shortcuts(&mut self, ui: &Ui) -> bool {
        let key = |k| ui.input(|i| i.key_pressed(k));
        if self.hud.menu.is_some() {
            if key(Key::Escape) {
                self.hud.menu = None;
                self.hud.show();
            }
            return true;
        }
        if ui.input(|i| i.modifiers.ctrl) {
            if key(Key::Comma) {
                self.settings_page(0);
                return true;
            }
            if key(Key::K) || key(Key::E) {
                self.settings_page(2);
                return true;
            }
            if key(Key::D) {
                self.downloads.open = true;
                return true;
            }
            if key(Key::C) && self.path.is_some() {
                self.copy();
                return true;
            }
        }
        if self.path.is_none() || !self.error.is_empty() {
            return false;
        }
        if self.hidden_click(ui) {
            self.hud.hidden = false;
            return true;
        }
        if key(Key::H) {
            self.hud.hidden = !self.hud.hidden;
            self.hud.info = false;
        }
        if key(Key::I) {
            self.hud.info ^= true;
            self.hud.hidden = false;
        }
        if key(Key::Escape) && (self.hud.info || self.hud.hidden) {
            self.hud.info = false;
            self.hud.hidden = false;
            return true;
        }
        if key(Key::Z) {
            self.zoom_by(1.25, ui.max_rect());
        }
        if key(Key::L) && self.is_video {
            self.hud.repeat ^= true;
            self.video.send(Action::Repeat(self.hud.repeat));
        }
        if key(Key::S) && self.is_video {
            self.capture();
        }
        if key(Key::Delete) && self.error.is_empty() {
            self.hud.menu = Some(Menu::Delete);
            self.hud.hidden = false;
            return true;
        }
        if let Some(pos) = ui.input(|i| {
            i.pointer
                .secondary_clicked()
                .then(|| i.pointer.hover_pos())
                .flatten()
        }) {
            self.hud.menu = Some(Menu::Context(pos));
            self.hud.hidden = false;
            self.hud.info = false;
            return true;
        }
        false
    }
    pub fn overlay(&mut self, ui: &mut Ui, alpha: f32) {
        let custom = self.settings.theme == settings::Theme::Glass && !self.full;
        if self.hud.hidden || alpha <= 0. {
            if custom {
                let r = ui.max_rect();
                if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| p.y < 52.)) {
                    let b = Rect::from_min_size(r.min, vec2(r.width(), 52.));
                    ui.painter().rect_filled(b, 0, self.settings.theme.low());
                    caption(ui, r, self.settings.theme.ink(), 5., r.right() - 138.);
                } else if !ui.input(|i| i.viewport().maximized.unwrap_or(false)) {
                    resize_window(ui, r);
                }
            }
            if self.is_video && alpha <= 0. {
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            }
            return;
        }
        let r = ui.max_rect();
        let t = self.settings.theme;
        let ink = t.ink();
        let muted = t.muted();
        let w = r.width() - if custom { 138. } else { 0. };
        let x = r.left() + w;
        let small = w < 720.;
        let [mw, mh] = if self.is_video {
            self.video.state.size
        } else {
            self.meta.size
        };
        let res = format!("{mw} × {mh}");
        let fps = self.video.state.fps;
        let dims = if self.is_video && fps > 0. {
            format!("{res} · {fps:.0} fps")
        } else {
            res.clone()
        };
        let name = self
            .path
            .as_ref()
            .unwrap()
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let menu = self.hud.menu;
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            ui.set_opacity(alpha);
            if menu.is_some() {
                ui.disable();
                ui.set_opacity(alpha);
            }
            let p = ui.painter().clone();
            self.surface(
                ui,
                Rect::from_min_size(r.min, vec2(r.width(), 56.)),
                0.,
                t.low(),
                alpha,
            );
            let brand = box_at(61., 28., 88., 30.);
            let b = click(ui, brand, "Menú");
            if b.hovered() || menu.is_some() {
                p.rect_filled(brand, 8, t.high());
            }
            bold(ui, pos2(26., 28.), A::LEFT_CENTER, "RVisor", 14., ink);
            glyph(ui, pos2(89., 28.), "\u{e5cf}", 17., muted);
            if b.clicked() {
                self.hud.menu = Some(Menu::Main);
                self.hud.info = false;
            }
            label(ui, pos2(114., 28.), A::CENTER_CENTER, "/", 14., muted);
            let end = if small {
                x - 136.
            } else if w > 1000. {
                x - 402.
            } else {
                x - 277.
            };
            let dw = if w > 780. && self.settings.options.resolution && mw > 0 {
                if self.is_video { 174. } else { 112. }
            } else {
                0.
            };
            if custom {
                caption(ui, r, ink, 108., if w < 272. { x - 92. } else { end });
                p.vline(x, 17.0..=37.0, Stroke::new(1., t.edge()));
            }
            let tw = (end - 132. - dw).max(0.).min(
                p.layout_no_wrap(name.clone(), FontId::proportional(13.), ink)
                    .size()
                    .x
                    + 4.,
            );
            if tw > 12. {
                clipped(
                    ui,
                    Rect::from_min_size(pos2(128., 12.), vec2(tw, 32.)),
                    &name,
                    ink,
                );
            }
            if dw > 0. {
                let badge = box_at(136. + tw + dw / 2., 28., dw, 24.);
                p.rect_filled(badge, 4, t.high());
                mono(ui, badge.center(), A::CENTER_CENTER, &dims, muted);
            }
            if w > 1000. {
                let kind = if self.is_video {
                    "Video"
                } else if self.meta.format == "RAW" {
                    "Foto RAW"
                } else {
                    "Foto"
                };
                let badge = box_at((w * 0.62).max(206. + tw + dw), 28., 96., 26.);
                p.rect_filled(badge, 8, PRIMARY);
                glyph(
                    ui,
                    badge.left_center() + vec2(16., 0.),
                    if self.is_video {
                        "\u{e02c}"
                    } else {
                        "\u{e3f4}"
                    },
                    15.,
                    Color::WHITE,
                );
                label(
                    ui,
                    badge.center() + vec2(9., 0.),
                    A::CENTER_CENTER,
                    kind,
                    12.,
                    Color::WHITE,
                );
            }
            if !small {
                let path = self.path.as_ref().unwrap();
                let starred = self.hud.favorites.contains(path);
                let star = box_at(x - 150., 28., 34., 34.);
                let response = click(ui, star, "favorito").on_hover_text(if starred {
                    "Quitar de favoritos"
                } else {
                    "Marcar como favorito"
                });
                glyph(
                    ui,
                    star.center(),
                    if starred { "\u{e838}" } else { "\u{e83a}" },
                    19.,
                    if starred || response.hovered() {
                        t.accent(self.hud.tint)
                    } else {
                        muted
                    },
                );
                if response.clicked() {
                    self.hud.favorite(path);
                }
                let open = box_at(x - 215., 28., 78., 28.);
                p.rect_filled(open, 8, t.high());
                if self.tool(ui, open, "    Abrir", "Abrir archivo · Ctrl+O", false) {
                    self.bus.dialog();
                }
                glyph(ui, open.left_center() + vec2(16., 0.), "\u{e2c8}", 16., ink);
            }
            if w >= 272.
                && self.tool(
                    ui,
                    box_at(x - 111., 28., 34., 34.),
                    "\u{e8f5}",
                    "Ocultar HUD · H",
                    false,
                )
            {
                self.hud.hidden = true;
                self.hud.info = false;
            }
            if self.tool(
                ui,
                box_at(x - 72., 28., 34., 34.),
                "\u{e429}",
                "Configuración",
                false,
            ) {
                self.settings_page(0);
            }
            if self.tool(
                ui,
                box_at(x - 33., 28., 34., 34.),
                if self.full { "\u{e5d1}" } else { "\u{e5d0}" },
                "Pantalla completa · F",
                false,
            ) {
                self.full ^= true;
                ui.ctx().send_viewport_cmd(Cmd::Fullscreen(self.full));
            }
            if self.settings.options.arrows && !self.hud.info {
                let idx = self
                    .folder
                    .iter()
                    .position(|f| Some(f) == self.path.as_ref());
                for (dir, cx, ic, tip) in [
                    (
                        -1isize,
                        if small { 26. } else { 52. },
                        "\u{e5cb}",
                        "Anterior",
                    ),
                    (
                        1,
                        r.right() - if small { 26. } else { 52. },
                        "\u{e5cc}",
                        "Siguiente",
                    ),
                ] {
                    let b = box_at(cx, r.center().y - 12., 40., 40.);
                    shadow(ui, b, 8);
                    self.surface(ui, b, 8., t.surface(), alpha);
                    if idx.is_some_and(|i| i.wrapping_add_signed(dir) < self.folder.len()) {
                        if self.tool(ui, b, ic, tip, false) {
                            self.navigate(dir);
                            return;
                        }
                    } else {
                        glyph(ui, b.center(), ic, 19., muted.gamma_multiply(0.4));
                    }
                }
            }
            self.dock(ui, r, alpha);
            if self.hud.info {
                let b = Rect::from_min_size(pos2(r.right() - 316., 68.), vec2(300., 158.));
                self.floating(ui, b, t.surface());
                bold(
                    ui,
                    b.min + vec2(16., 22.),
                    A::LEFT_CENTER,
                    "Datos del archivo",
                    15.,
                    ink,
                );
                if self.tool(
                    ui,
                    box_at(b.right() - 22., 90., 30., 30.),
                    "\u{e5cd}",
                    "Cerrar datos",
                    false,
                ) {
                    self.hud.info = false;
                }
                clipped(
                    ui,
                    Rect::from_min_size(b.min + vec2(16., 40.), vec2(266., 22.)),
                    &name,
                    ink,
                );
                mono(ui, b.min + vec2(16., 78.), A::LEFT_CENTER, &dims, muted);
                let pos = self
                    .folder
                    .iter()
                    .position(|f| Some(f) == self.path.as_ref())
                    .map_or(String::new(), |i| {
                        format!("{} / {}", i + 1, self.folder.len())
                    });
                let kind = args::extension(self.path.as_ref().unwrap()).to_uppercase();
                mono(
                    ui,
                    b.min + vec2(16., 103.),
                    A::LEFT_CENTER,
                    &format!("{kind}   {pos}"),
                    muted,
                );
                let extra = if self.is_video {
                    format!("Duración  {}", clock(self.video.state.duration))
                } else {
                    self.meta.camera.clone()
                };
                clipped(
                    ui,
                    Rect::from_min_size(b.min + vec2(16., 118.), vec2(268., 28.)),
                    &extra,
                    muted,
                );
            }
        });
        if let Some(m) = menu {
            self.popup(ui, r, m);
        }
        if let Some((at, msg)) = &self.hud.toast
            && at.elapsed() < Duration::from_secs(2)
        {
            let b = box_at(r.center().x, 86., 296., 36.);
            self.floating(ui, b, t.surface());
            clipped(ui, b.shrink2(vec2(14., 0.)), msg, ink);
        }
    }
    fn dock(&mut self, ui: &Ui, r: Rect, alpha: f32) {
        let t = self.settings.theme;
        let p = ui.painter();
        let video = self.is_video;
        let wide = r.width() > 760.;
        let hints = r.height() > 420. && r.width() > 560.;
        let width = (r.width() - 24.).min(if video {
            if wide { 1000. } else { 700. }
        } else {
            420.
        });
        let y = r.bottom() - if hints { 74. } else { 41. };
        let b = box_at(r.center().x, y, width, 60.);
        if let Some(layer) = self.glass.layer {
            p.add(layer.shape(b, 16., alpha));
        } else {
            self.floating(ui, b, t.surface());
        }
        let left = b.left();
        let right = b.right();
        let button = |x, w| box_at(x, y, w, 36.);
        let tiny = video && width < 560.;
        let zoom = if tiny { 0. } else { 146. };
        let info = if tiny { 38. } else { 80. };
        let end = right - info - 14.;
        let start = end - zoom;
        if video {
            let s = &self.video.state;
            if self.tool(
                ui,
                button(left + 32., 36.),
                if s.paused { "\u{e037}" } else { "\u{e034}" },
                "Reproducir o pausar",
                true,
            ) {
                self.video.send(Action::Pause);
            }
            if self.tool(
                ui,
                button(left + 72., 34.),
                if s.mute { "\u{e04f}" } else { "\u{e050}" },
                "Volumen · M para silenciar",
                false,
            ) {
                self.hud.menu = Some(Menu::Volume);
            }
            let mut a = left + 90.;
            if wide {
                if self.tool(
                    ui,
                    button(a + 26., 52.),
                    &format!("{}×", SPEEDS[self.hud.speed]),
                    "Velocidad",
                    false,
                ) {
                    self.hud.speed = (self.hud.speed + 1) % SPEEDS.len();
                    self.video.send(Action::Speed(SPEEDS[self.hud.speed]));
                }
                if self.tool(
                    ui,
                    button(a + 73., 32.),
                    "\u{e627}",
                    "Repetir",
                    self.hud.repeat,
                ) {
                    self.hud.repeat ^= true;
                    self.video.send(Action::Repeat(self.hud.repeat));
                }
                a += 94.;
            }
            let z = start - if wide { 82. } else { 6. };
            mono(
                ui,
                pos2(a + 28., y),
                A::CENTER_CENTER,
                &clock(s.time),
                t.ink(),
            );
            mono(
                ui,
                pos2(z - 28., y),
                A::CENTER_CENTER,
                &clock(s.duration),
                t.muted(),
            );
            if let Some(v) = self.slider(
                ui,
                Rect::from_min_max(pos2(a + 56., y - 15.), pos2(z - 56., y + 15.)),
                (s.time / s.duration.max(0.01)) as f32,
                "avance",
            ) {
                self.video.send(Action::Seek(s.duration * v as f64, true));
            }
            if wide {
                if self.tool(ui, button(z + 18., 34.), "\u{e41a}", "Rotar video", false) {
                    self.video.send(Action::Rotate);
                }
                if self.tool(
                    ui,
                    button(z + 55., 34.),
                    "\u{e3b0}",
                    "Capturar fotograma",
                    false,
                ) {
                    self.capture();
                }
            }
        } else {
            if self.tool(ui, button(left + 28., 36.), "\u{e41a}", "Rotar 90°", false) {
                self.rotation = (self.rotation + 1) % 4;
                self.zoom_by(0., r);
            }
            if self.tool(
                ui,
                button((left + 46. + start) / 2., (start - left - 46.).min(80.)),
                &format!("{:.0}%", self.scale * 100.),
                "Tamaño real",
                false,
            ) {
                self.zoom = Some(1.);
                self.offset = Vec2::ZERO;
            }
        }
        if !tiny {
            p.rect_filled(button(start + 70., 140.), 8, t.low());
            let txt = if video && self.video.percent() != 100. {
                format!("{:.0}%", self.video.percent())
            } else {
                "Ajustar".into()
            };
            for (x, w, s, tip, f) in [
                (18., 34., "\u{e15b}", "Alejar", 0.8),
                (70., 70., txt.as_str(), "Ajustar al lienzo", 0.),
                (122., 34., "\u{e145}", "Acercar", 1.25),
            ] {
                if self.tool(ui, button(start + x, w), s, tip, false) {
                    self.zoom_by(f, r);
                }
            }
        }
        let data = button(end + info / 2., info - 4.);
        p.rect_filled(data, 8, t.high());
        if self.tool(
            ui,
            data,
            if tiny { "\u{e88e}" } else { "    Datos" },
            "Datos · I",
            self.hud.info,
        ) {
            self.hud.info ^= true;
        }
        if !tiny {
            glyph(
                ui,
                data.left_center() + vec2(16., 0.),
                "\u{e88e}",
                15.,
                t.ink(),
            );
        }
        if hints {
            let mut x = r.center().x - if video { 194. } else { 162. };
            for (key, s, len) in [
                (
                    if video { "Espacio" } else { "R" },
                    if video { "Reproducir" } else { "Rotar" },
                    if video { 150. } else { 86. },
                ),
                ("Z", "Zoom", 77.),
                ("I", "Datos", 77.),
                ("H", "Ocultar HUD", 110.),
            ] {
                let w = key.len() as f32 * 7. + 10.;
                let b = box_at(x + w / 2., y + 46., w, 17.);
                p.rect_filled(b, 4, t.surface());
                mono(ui, b.center(), A::CENTER_CENTER, key, t.muted());
                label(
                    ui,
                    pos2(x + w + 5., y + 46.),
                    A::LEFT_CENTER,
                    s,
                    12.,
                    t.muted(),
                );
                x += len;
            }
        }
    }
    fn slider(&self, ui: &Ui, r: Rect, f: f32, id: &str) -> Option<f32> {
        let res = ui
            .interact(r, ui.scope_id().with(id), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let p = ui.painter();
        let t = self.settings.theme;
        let c = t.accent(self.hud.tint);
        let a = r.left_center();
        let mid = a + vec2(r.width() * f.clamp(0., 1.), 0.);
        p.line_segment(
            [a, r.right_center()],
            Stroke::new(5., t.ink().gamma_multiply(0.16)),
        );
        p.line_segment([a, mid], Stroke::new(5., c));
        p.circle_filled(mid, if res.hovered() { 8. } else { 7. }, c);
        if res.clicked() || res.dragged() {
            return res
                .interact_pointer_pos()
                .map(|v| ((v.x - a.x) / r.width()).clamp(0., 1.));
        }
        None
    }

    fn popup(&mut self, ui: &Ui, r: Rect, m: Menu) {
        let t = self.settings.theme;
        let recent: Vec<_> = self
            .hud
            .history
            .iter()
            .take(6)
            .map(|e| &e.0)
            .chain(
                self.hud
                    .favorites
                    .iter()
                    .filter(|p| !self.hud.history.iter().any(|e| e.0 == **p))
                    .take(4),
            )
            .collect();
        let mut rows = vec![];
        let mut origin = pos2(18., 52.);
        match m {
            Menu::Main => {
                rows.extend([
                    ("\u{e2c8}", "Abrir archivo…", "Ctrl+O"),
                    ("\u{e8b5}", "Recientes", "›"),
                    ("\u{e41a}", "Rotar 90°", "R"),
                ]);
                if self.is_video {
                    rows.push(("\u{e3b0}", "Capturar fotograma", "S"));
                } else {
                    rows.push(("\u{e8d4}", "Convertir imagen", "Ctrl+K"));
                }
                rows.extend([
                    (
                        "\u{e30a}",
                        "Siempre visible",
                        if self.hud.pinned { "●" } else { "" },
                    ),
                    ("\u{e429}", "Configuración", "Ctrl+,"),
                    ("\u{e5c4}", "Volver al inicio", "Esc"),
                ]);
            }
            Menu::Context(pos) => {
                origin = pos;
                rows.extend([
                    ("\u{e14d}", "Copiar imagen", "Ctrl+C"),
                    ("\u{e3c2}", "Voltear horizontal", ""),
                    ("\u{e2c7}", "Mostrar en carpeta", ""),
                    ("\u{e872}", "Mover a papelera", "Supr"),
                ]);
            }
            Menu::Recent => {
                for path in &recent {
                    rows.push((
                        if self.hud.favorites.contains(path) {
                            "\u{e838}"
                        } else {
                            "\u{e8b5}"
                        },
                        path.file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Archivo"),
                        "",
                    ));
                }
                rows.push(("\u{e5c4}", "Volver al menú", ""));
            }
            Menu::Delete => {
                origin = r.center() - vec2(132., 64.);
                rows.extend([
                    ("\u{e872}", "¿Mover a la papelera?", ""),
                    ("\u{e872}", "Confirmar", ""),
                    ("\u{e5cd}", "Cancelar", "Esc"),
                ]);
            }
            Menu::Volume => {
                let s = &self.video.state;
                let b = box_at(
                    r.center().x - (r.width() - 24.).min(1000.) / 2. + 118.,
                    r.bottom()
                        - if r.height() > 420. && r.width() > 560. {
                            134.
                        } else {
                            101.
                        },
                    212.,
                    46.,
                );
                self.floating(ui, b, t.surface());
                if self.tool(
                    ui,
                    box_at(b.left() + 22., b.center().y, 34., 32.),
                    if s.mute { "\u{e04f}" } else { "\u{e050}" },
                    "Silenciar",
                    false,
                ) {
                    self.video.send(Action::Mute);
                }
                if let Some(v) = self.slider(
                    ui,
                    box_at(b.left() + 98., b.center().y, 106., 28.),
                    if s.mute { 0. } else { s.volume as f32 / 100. },
                    "volumen",
                ) {
                    self.video
                        .send(Action::SetVolume((v * 100.).round() as i32));
                }
                mono(
                    ui,
                    b.right_center() - vec2(10., 0.),
                    A::RIGHT_CENTER,
                    &format!("{}%", s.volume),
                    t.ink(),
                );
                if outside(ui, b) {
                    self.hud.menu = None;
                }
                return;
            }
        }
        let h = ((r.height() - 24.) / rows.len() as f32).min(40.);
        let size = vec2(264., h * rows.len() as f32 + 16.);
        let b = Rect::from_min_size(
            origin.clamp(r.min + vec2(4., 4.), r.max - size - vec2(4., 4.)),
            size,
        );
        self.floating(ui, b, t.surface());
        if outside(ui, b) {
            self.hud.menu = None;
            return;
        }
        let mut picked = if matches!(m, Menu::Delete) && !self.settings.options.confirm {
            Some(1)
        } else {
            None
        };
        for (i, (ic, title, key)) in rows.iter().enumerate() {
            let row = Rect::from_min_size(b.min + vec2(8., 8. + i as f32 * h), vec2(248., h));
            let res = click(ui, row, &format!("item{i}"));
            if res.hovered() {
                ui.painter().rect_filled(row, 8, t.high());
            }
            if matches!(m, Menu::Main) && [2, 5].contains(&i)
                || matches!(m, Menu::Context(_)) && i == 3
            {
                ui.painter()
                    .line_segment([row.left_top(), row.right_top()], Stroke::new(1., t.edge()));
            }
            let col = if *title == "Mover a papelera" || *title == "Confirmar" {
                if t == Theme::White {
                    Color::DARK_RED
                } else {
                    Color::from_rgb(255, 180, 171)
                }
            } else {
                t.ink()
            };
            glyph(ui, row.left_center() + vec2(17., 0.), ic, 16., t.muted());
            clipped(
                ui,
                Rect::from_min_size(
                    row.min + vec2(34., 0.),
                    vec2(if key.is_empty() { 202. } else { 154. }, h),
                ),
                title,
                col,
            );
            mono(
                ui,
                row.right_center() - vec2(10., 0.),
                A::RIGHT_CENTER,
                key,
                if *key == "●" { COLORS[0] } else { t.muted() },
            );
            if res.clicked() {
                picked = Some(i);
            }
        }
        let Some(i) = picked else { return };
        self.hud.menu = None;
        self.hud.last = Instant::now();
        let Some(path) = self.path.clone() else {
            return;
        };
        match (m, i) {
            (Menu::Main, 0) => self.bus.dialog(),
            (Menu::Main, 1) => self.hud.menu = Some(Menu::Recent),
            (Menu::Main, 2) => {
                if self.is_video {
                    self.video.send(Action::Rotate)
                } else {
                    self.rotation = (self.rotation + 1) % 4;
                    self.zoom_by(0., r);
                }
            }
            (Menu::Main, 3) => {
                if self.is_video {
                    self.capture()
                } else {
                    self.settings_page(2)
                }
            }
            (Menu::Main, 4) => {
                self.hud.pinned ^= true;
                ui.ctx()
                    .send_viewport_cmd(Cmd::WindowLevel(if self.hud.pinned {
                        egui::WindowLevel::AlwaysOnTop
                    } else {
                        egui::WindowLevel::Normal
                    }));
            }
            (Menu::Main, 5) => self.settings_page(0),
            (Menu::Main, 6) => self.home(),
            (Menu::Recent, i) => {
                if let Some(path) = recent.get(i) {
                    self.bus.send(Event::Open((*path).clone()));
                } else {
                    self.hud.menu = Some(Menu::Main);
                }
            }
            (Menu::Context(_), 0) => self.copy(),
            (Menu::Context(_), 1) => {
                self.hud.flip ^= true;
                if self.is_video {
                    self.video.send(Action::Flip(self.hud.flip));
                }
            }
            (Menu::Context(_), 2) => {
                let _ = std::process::Command::new("explorer.exe")
                    .arg("/select,")
                    .arg(path)
                    .spawn();
            }
            (Menu::Context(_), 3) => self.hud.menu = Some(Menu::Delete),
            (Menu::Delete, 1) => {
                if path.is_file() && trash::delete(&path).is_ok() {
                    if self.hud.favorites.contains(&path) {
                        self.hud.favorite(&path);
                    }
                    self.hud.history.retain(|e| e.0 != path);
                    self.hud.save_history();
                    self.home();
                } else {
                    self.hud.notice("No se pudo mover a la papelera".into());
                }
            }
            _ => {}
        }
    }
}
fn outside(ui: &Ui, r: Rect) -> bool {
    ui.input(|i| {
        i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|p| !r.contains(p))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encuadre_y_hud() {
        let v = Rect::from_min_size(Pos2::ZERO, vec2(1280., 1024.));
        let frame = stage(v, false);
        assert_eq!(frame.width(), 1024.);
        assert_eq!(frame.center().x, v.center().x);
        assert_eq!(stage(v, true), v);
        assert!(hit(v, pos2(300., 30.)) && hit(v, pos2(640., 950.)));
        assert!(!hit(v, v.center()));
    }
    #[test]
    fn miniatura_vertical() {
        let im = egui::ColorImage::new([1, 10], vec![Color::RED; 10]);
        assert_eq!(thumbnail(&im), [255, 0, 0, 255].repeat(64 * 48));
    }
    #[test]
    fn tiempo() {
        assert_eq!(clock(75.3), "01:15");
    }
}
