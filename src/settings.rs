use super::*;
use egui::{Color32 as C, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::{Foundation::ERROR_FILE_NOT_FOUND, System::Registry::*, UI::Shell::ShellExecuteW},
    w,
};

#[cfg(not(test))]
const RUN: *const u16 = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
#[cfg(test)]
const RUN: *const u16 = w!(r"Software\VisorTest.4257B1F0.Startup");
const VALUE: *const u16 = w!("VisorRust");
fn launch_command() -> Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let exe = std::env::current_exe()?;
    let command: Vec<u16> = std::iter::once(34)
        .chain(exe.as_os_str().encode_wide())
        .chain([34, 0])
        .collect();
    anyhow::ensure!(
        command.len() <= 260,
        "Ruta demasiado larga para el inicio de Windows"
    );
    Ok(command)
}
fn checked(code: u32) -> Result<()> {
    if code != 0 {
        return Err(std::io::Error::from_raw_os_error(code as i32).into());
    }
    Ok(())
}
pub fn startup(change: Option<bool>) -> Result<bool> {
    let cmd = launch_command()?;
    // Solo se modifica el valor de Visor, por usuario y tras accionar el interruptor.
    unsafe {
        if let Some(on) = change {
            let rc = if on {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    RUN,
                    VALUE,
                    REG_SZ,
                    cmd.as_ptr().cast(),
                    (cmd.len() * 2) as u32,
                )
            } else {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, VALUE)
            };
            if !on && rc == ERROR_FILE_NOT_FOUND {
                return Ok(false);
            }
            checked(rc)?;
        }
        let mut bytes = [0u16; 261];
        let mut n = std::mem::size_of_val(&bytes) as u32;
        let rc = RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            VALUE,
            RRF_RT_REG_SZ,
            null_mut(),
            bytes.as_mut_ptr().cast(),
            &mut n,
        );
        if rc == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        checked(rc)?;
        Ok(bytes.get(..(n / 2) as usize) == Some(cmd.as_slice()))
    }
}
pub fn defaults() -> bool {
    // En sistemas anteriores Windows abre la lista general de aplicaciones.
    unsafe {
        let mut len = 0;
        let installed = RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\RegisteredApplications"),
            VALUE,
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut len,
        ) == 0;
        let uri = if installed {
            w!("ms-settings:defaultapps?registeredAppUser=VisorRust")
        } else {
            w!("ms-settings:defaultapps")
        };
        ShellExecuteW(null_mut(), w!("open"), uri, null(), null(), 1) as isize > 32
    }
}
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Theme {
    White,
    #[default]
    Black,
    Glass,
    Pink,
}
impl Theme {
    pub fn parse(s: &str) -> Self {
        match s.trim() {
            "Blanco" => Self::White,
            "Liquid Glass" => Self::Glass,
            "Rosa" => Self::Pink,
            _ => Self::Black,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::White => "Blanco",
            Self::Black => "Negro",
            Self::Glass => "Liquid Glass",
            Self::Pink => "Rosa",
        }
    }
    pub fn bg(self) -> C {
        match self {
            Self::White => C::from_rgb(247, 248, 251),
            Self::Black => C::from_rgb(7, 7, 8),
            Self::Glass => C::from_rgb(27, 39, 68),
            Self::Pink => C::from_rgb(255, 229, 239),
        }
    }
    pub fn ink(self) -> C {
        match self {
            Self::White => C::from_rgb(23, 26, 35),
            Self::Pink => C::from_rgb(92, 30, 63),
            _ => C::WHITE,
        }
    }
    pub fn muted(self) -> C {
        match self {
            Self::White => C::from_rgb(86, 92, 108),
            Self::Pink => C::from_rgb(139, 70, 102),
            _ => C::from_rgb(192, 196, 207),
        }
    }
    pub fn accent(self, tint: usize) -> C {
        let c = hud::COLORS[tint % hud::COLORS.len()];
        if matches!(self, Self::White | Self::Pink) {
            if c == C::WHITE {
                return self.ink();
            }
            C::from_rgb(c.r() / 2, c.g() / 2, c.b() / 2)
        } else {
            c
        }
    }
    pub fn surface(self) -> C {
        match self {
            Self::Black => C::from_rgba_unmultiplied(20, 20, 23, 235),
            Self::White => C::from_rgba_unmultiplied(255, 255, 255, 242),
            Self::Glass => C::from_rgb(24, 32, 49),
            Self::Pink => C::from_rgba_unmultiplied(255, 244, 249, 241),
        }
    }
    pub fn edge(self) -> C {
        match self {
            Self::Glass => C::from_white_alpha(100),
            Self::Black => C::from_white_alpha(34),
            _ => self.ink().gamma_multiply(0.15),
        }
    }
    pub fn background(self, ui: &Ui) {
        let r = ui.max_rect();
        if self != Self::Glass {
            ui.painter().rect_filled(r, 0, self.bg());
            return;
        }
        let mut mesh = egui::Mesh::default();
        for (pos, c) in [
            (r.left_top(), [58, 118, 147]),
            (r.right_top(), [31, 35, 67]),
            (r.right_bottom(), [120, 90, 164]),
            (r.left_bottom(), [15, 30, 57]),
        ] {
            mesh.colored_vertex(pos, C::from_rgb(c[0], c[1], c[2]));
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(mesh);
    }
}
#[derive(Default)]
pub struct Settings {
    pub tab: usize,
    pub options: Options,
    pub convert: convert::Converter,
    pub update: update::Updater,
    pub open: bool,
    pub theme: Theme,
    pub enabled: Option<bool>,
    pub error: String,
}
fn button(ui: &Ui, id: &str, r: Rect) -> egui::Response {
    ui.interact(r, ui.scope_id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn text(ui: &Ui, pos: Pos2, label: &str, size: f32, color: C) {
    ui.painter().text(
        pos,
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(size),
        color,
    );
}
fn gear(ui: &Ui, c: Pos2, color: C) {
    let p = ui.painter();
    let mut points = Vec::new();
    for k in 0..8 {
        for (delta, radius) in [
            (-0.39, 8.),
            (-0.22, 8.),
            (-0.14, 10.6),
            (0.14, 10.6),
            (0.22, 8.),
        ] {
            let a = k as f32 * std::f32::consts::FRAC_PI_4 + delta;
            points.push(c + Vec2::angled(a) * radius);
        }
    }
    p.add(egui::Shape::closed_line(points, Stroke::new(1.65, color)));
    p.circle_stroke(c, 3.3, Stroke::new(1.65, color));
}
fn tile(ui: &Ui, r: Rect, t: Theme, selected: bool, ink: C) -> bool {
    let res = button(ui, t.name(), r.expand(3.));
    let p = ui.painter();
    p.rect_filled(r, 10., t.bg());
    let frame = r.shrink(5.);
    let c = frame.center();
    let accent = match t {
        Theme::White => C::from_rgb(96, 118, 169),
        Theme::Black => C::from_gray(165),
        Theme::Glass => C::from_rgb(147, 215, 255),
        Theme::Pink => C::from_rgb(218, 96, 150),
    };
    if t == Theme::Glass {
        for k in (0..9).rev() {
            let center = c + vec2(0., -4.);
            p.rect_filled(
                Rect::from_center_size(
                    center,
                    vec2(
                        r.width() - 4. - k as f32 * 2.,
                        r.height() - 12. - k as f32 * 2.,
                    ),
                ),
                10.,
                C::from_rgba_unmultiplied(74, 135, 241, 12),
            );
        }
    }
    p.circle_filled(frame.right_top() + vec2(-12., 10.), 5., accent);
    if selected {
        let x = r.left_top() + vec2(14., 14.);
        p.circle_filled(x, 8., ink);
        p.add(egui::Shape::line(
            vec![x + vec2(-3.6, 0.), x + vec2(-1., 2.5), x + vec2(4., -3.)],
            Stroke::new(
                1.8,
                if ink.r() as u16 + ink.g() as u16 + ink.b() as u16 > 400 {
                    C::BLACK
                } else {
                    C::WHITE
                },
            ),
        ));
    }
    let mountain = |x: f32, w: f32, h: f32, col: C| {
        let base = pos2(c.x + x, frame.bottom() - 4.);
        p.add(egui::Shape::convex_polygon(
            vec![base - vec2(w, 0.), base - vec2(0., h), base + vec2(w, 0.)],
            col,
            Stroke::NONE,
        ));
    };
    mountain(
        frame.width() * 0.14,
        frame.width() * 0.34,
        19.,
        accent.gamma_multiply(0.65),
    );
    mountain(-frame.width() * 0.14, frame.width() * 0.32, 29., accent);
    let mini = Rect::from_center_size(
        pos2(c.x, frame.bottom() - 5.),
        vec2(frame.width() * 0.65, 8.),
    );
    p.rect_filled(mini, 4., t.surface());
    p.rect_stroke(mini, 4., Stroke::new(1., t.edge()), StrokeKind::Inside);
    p.rect_stroke(
        r,
        10.,
        Stroke::new(1., ink.gamma_multiply(0.22)),
        StrokeKind::Inside,
    );
    if selected || res.hovered() {
        p.rect_stroke(
            r.expand(3.),
            12.,
            Stroke::new(if selected { 2. } else { 1. }, ink),
            StrokeKind::Inside,
        );
    }
    p.text(
        r.center_bottom() + vec2(0., 17.),
        egui::Align2::CENTER_CENTER,
        t.name(),
        egui::FontId::proportional(if r.width() < 80. { 11. } else { 13. }),
        ink,
    );
    res.clicked()
}
impl App {
    pub fn settings_gear(&mut self, ui: &Ui, c: Pos2, alpha: f32, standalone: bool) {
        let r = Rect::from_center_size(c, Vec2::splat(40.));
        let t = self.panel_theme();
        let res = button(ui, "preferencias", r).on_hover_text("Ajustes · Ctrl + ,");
        if let Some(layer) = self.glass.layer.filter(|_| standalone) {
            ui.painter().add(layer.shape(r, 20., alpha));
        } else if standalone || res.hovered() {
            ui.painter()
                .rect_filled(r, 14., t.surface().gamma_multiply(alpha));
            ui.painter().rect_stroke(
                r,
                14.,
                Stroke::new(1., t.edge().gamma_multiply(alpha)),
                StrokeKind::Inside,
            );
        }
        gear(ui, c, t.ink().gamma_multiply(alpha));
        if self.settings.update.available().is_some() && !standalone {
            ui.painter().circle_filled(
                c + vec2(12., -12.),
                4.,
                t.accent(self.hud.tint).gamma_multiply(alpha),
            );
        }
        if res.clicked() {
            if !standalone && self.settings.update.available().is_some() {
                self.settings.tab = 4;
            }
            self.settings.open = true;
            self.settings.error.clear();
            let _ = self.log.send("inicio?".into());
        }
    }
}
mod panel;
pub use panel::Options;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temas() {
        for theme in [Theme::Black, Theme::White, Theme::Glass, Theme::Pink] {
            assert_eq!(Theme::parse(theme.name()), theme);
            assert_ne!(theme.bg(), theme.ink());
        }
        assert_eq!(Theme::parse("otro"), Theme::Black);
    }
    #[test]
    fn inicio_aislado() -> Result<()> {
        assert!(!startup(None)?);
        assert!(startup(Some(true))?);
        assert!(startup(None)?);
        assert!(!startup(Some(false))?);
        checked(unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, RUN) })?;
        Ok(())
    }
    #[test]
    fn comando_inicio() -> Result<()> {
        let cmd = launch_command()?;
        assert_eq!(cmd.first(), Some(&34));
        assert!(cmd.ends_with(&[34, 0]));
        Ok(())
    }
}
