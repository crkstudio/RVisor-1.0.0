use super::*;
use egui::{Color32 as C, Pos2, Rect, Sense, Stroke, Ui, vec2};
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
    pub fn low(self) -> C {
        match self {
            Self::Black => C::from_rgb(29, 27, 25),
            Self::White => C::from_rgb(249, 242, 238),
            _ => self.surface(),
        }
    }
    pub fn high(self) -> C {
        match self {
            Self::Black => C::from_rgb(44, 41, 39),
            Self::White => C::from_rgb(232, 225, 221),
            _ => self.surface().lerp_to_gamma(self.ink(), 0.1),
        }
    }
    pub fn bg(self) -> C {
        match self {
            Self::White => C::from_rgb(255, 248, 244),
            Self::Black => C::from_rgb(21, 19, 17),
            Self::Glass => C::from_rgb(27, 39, 68),
            Self::Pink => C::from_rgb(255, 229, 239),
        }
    }
    pub fn ink(self) -> C {
        match self {
            Self::White => C::from_rgb(29, 27, 25),
            Self::Pink => C::from_rgb(92, 30, 63),
            _ => C::from_rgb(232, 225, 221),
        }
    }
    pub fn muted(self) -> C {
        match self {
            Self::White => C::from_rgb(89, 65, 58),
            Self::Pink => C::from_rgb(139, 70, 102),
            _ => C::from_rgb(225, 191, 181),
        }
    }
    pub fn accent(self, tint: usize) -> C {
        if tint == 0 && self == Self::White {
            return C::from_rgb(155, 47, 0);
        }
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
            Self::Black => C::from_rgb(33, 31, 29),
            Self::White => C::from_rgb(243, 237, 233),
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
    pub draft: Option<(Options, Theme, usize)>,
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
