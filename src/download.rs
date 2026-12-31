use super::*;
use egui::{Button, RichText};
mod native;

const SITES: [(&str, &str); 3] = [
    ("TikTok", "https://ssstik.io/es"),
    ("X / Twitter", "https://ssstwitter.com/es"),
    ("Instagram", "https://sssinstagram.com/es"),
];

fn post(input: &str) -> Option<(usize, &str)> {
    if input.len() > 4096
        || input.contains(['\\', '"'])
        || input.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    let (host, path) = input.strip_prefix("https://")?.split_once('/')?;
    let path = path.split(['?', '#']).next()?.trim_end_matches('/');
    let parts: Vec<_> = path.split('/').collect();
    let code = |s: &str| {
        !s.is_empty()
            && s.len() <= 128
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    let numeric = |s: &str| s.parse::<u64>().is_ok() && s.bytes().all(|b| b.is_ascii_digit());
    match host.to_ascii_lowercase().as_str() {
        "vm.tiktok.com" | "vt.tiktok.com" if code(path) => Some((0, path)),
        "www.tiktok.com" | "tiktok.com" | "m.tiktok.com" => match parts.as_slice() {
            ["t", key] if code(key) => Some((0, key)),
            [user, "video", id] if user.starts_with('@') && numeric(id) => Some((0, id)),
            _ => None,
        },
        "x.com" | "www.x.com" | "twitter.com" | "www.twitter.com" | "mobile.twitter.com" => {
            match parts.as_slice() {
                [_, "status", id, ..] | ["i", "web", "status", id, ..] if numeric(id) => {
                    Some((1, id))
                }
                _ => None,
            }
        }
        "instagram.com" | "www.instagram.com" | "instagr.am" => match parts.as_slice() {
            ["p" | "reel" | "reels" | "tv", key] | [_, "reel" | "p", key] if code(key) => {
                Some((2, key))
            }
            _ => None,
        },
        _ => None,
    }
}

fn platform(url: &str) -> Option<usize> {
    post(url).map(|p| p.0)
}
#[derive(Default)]
pub struct Downloads {
    pub open: bool,
    url: String,
    pub(crate) busy: bool,
    retry: bool,
    message: String,
    saved: Option<PathBuf>,
}

impl Downloads {
    pub fn progress(&mut self, text: String) {
        self.message = text;
    }
    pub fn finish(&mut self, result: Result<Option<PathBuf>>) {
        self.busy = false;
        self.retry = result.is_err() && platform(self.url.trim()) == Some(1);
        self.message = match result {
            Ok(Some(path)) => {
                self.saved = Some(path);
                "Video guardado".into()
            }
            Ok(None) => String::new(),
            Err(_) if self.retry => String::new(),
            Err(e) => e.to_string(),
        };
    }

    pub fn show(&mut self, ui: &egui::Ui, theme: settings::Theme, bus: &Bus) {
        let mut close = false;
        let size = ui.ctx().content_rect().size();
        let modal = egui::Modal::new(egui::Id::unique("descargas"))
            .frame(egui::Frame::new().fill(theme.surface()).stroke((1., theme.edge())).corner_radius(12.).inner_margin(20))
            .show(ui.ctx(), |ui| {
                ui.set_width((size.x-72.).min(420.));
                *ui.visuals_mut() = if matches!(theme, settings::Theme::White | settings::Theme::Pink) {egui::Visuals::light()} else {egui::Visuals::dark()};
                ui.visuals_mut().override_text_color = Some(theme.ink());
                if theme == settings::Theme::Glass {
                    let visuals = ui.visuals_mut();
                    visuals.extreme_bg_color = theme.low();
                    visuals.widgets.inactive.weak_bg_fill = theme.low();
                    visuals.widgets.hovered.weak_bg_fill = theme.high();
                    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1., theme.edge());
                    visuals.selection.bg_fill = hud::PRIMARY;
                }
                egui::ScrollArea::vertical().max_height(size.y-60.).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("Descargar video");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            close = ui.button("Cerrar").clicked();
                        });
                    });
                    ui.add_space(10.);
                    ui.label("Pegá el enlace de una publicación pública.");
                    ui.add_space(5.);
                    let mut start = false;
                    ui.add_enabled_ui(!self.busy, |ui| {
                        ui.horizontal(|ui| {
                            let edit = ui.add(egui::TextEdit::singleline(&mut self.url).hint_text("https://…").desired_width(ui.available_width()-67.).char_limit(4096));
                            if edit.changed() {
                                self.retry = false;
                                self.message.clear();
                                self.saved = None;
                            }
                            start = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                            if ui.button("Pegar").clicked() {
                                self.url.clear();
                                self.retry = false;
                                self.message.clear();
                                self.saved = None;
                                edit.request_focus();
                                ui.ctx().send_viewport_cmd(Cmd::RequestPaste);
                            }
                        });
                        ui.add_space(8.);
                        let site = platform(self.url.trim());
                        let title = if self.retry { "Reintentar descarga".to_owned() } else {site.map_or("Descargar MP4".to_owned(), |i| format!("Descargar MP4 de {}", SITES[i].0))};
                        start |= ui.add_sized([ui.available_width(),36.],Button::new(RichText::new(title).color(egui::Color32::WHITE).size(14.)).fill(hud::PRIMARY).corner_radius(8.)).clicked();
                        if start {
                            self.saved = None;
                            if site.is_some() {
                                self.busy = true;
                                self.message.clear();
                                let bus = bus.clone();
                                let url = self.url.trim().to_owned();
                                self.retry = false;
                                thread::spawn(move || bus.send(Event::Downloaded(native::download(&url, &bus))));
                            } else {
                                self.message = "Usá un enlace HTTPS de TikTok, X o Instagram a una publicación con video.".into();
                            }
                        }
                    });
                    if self.busy {
                        ui.horizontal(|ui| {ui.spinner(); ui.label(if self.message.is_empty() {"Elegí la carpeta de destino…"} else {&self.message});});
                    }
                    if !self.busy && !self.message.is_empty() {ui.label(&self.message);}
                    if let Some(path) = &self.saved {
                        if ui.button("Abrir video").clicked() {
                            bus.send(Event::Open(path.clone()));
                            close = true;
                        }
                    }
                    ui.add_space(10.);
                    ui.separator();
                    ui.label(RichText::new("Otros formatos en el navegador").color(theme.muted()));
                    ui.horizontal_wrapped(|ui| {
                        for (name,url) in SITES {ui.hyperlink_to(name,url);}
                    });
                });
            });
        if close || modal.should_close() {
            self.open = false;
        }
    }
}

#[test]
fn supported_posts_only() {
    for (url, site) in [
        ("https://vm.tiktok.com/abc/", 0),
        ("https://www.tiktok.com/@abc/video/123?foo=1", 0),
        ("https://x.com/a/status/123/video/1", 1),
        ("https://twitter.com/i/web/status/123", 1),
        ("https://www.instagram.com/reel/abc_12/?igsh=xyz", 2),
        ("https://instagram.com/p/abc/", 2),
    ] {
        assert_eq!(platform(url), Some(site));
    }
    for url in [
        "file:///video.mp4",
        "https://x.com.evil/a/status/123",
        "https://x.com@evil/a/status/123",
        "https://instagram.com/user/",
        "https://x.com/a/status/1 --exec",
        r"https://vm.tiktok.com/abc\foo",
    ] {
        assert_eq!(platform(url), None);
    }
}

#[test]
fn twitter_failure_is_quiet() {
    let mut panel = Downloads {
        url: "https://x.com/a/status/123".into(),
        busy: true,
        ..Default::default()
    };
    panel.finish(Err(anyhow::anyhow!("403")));
    assert!(panel.retry && !panel.busy && panel.message.is_empty() && panel.saved.is_none());
    panel.finish(Ok(Some("video.mp4".into())));
    assert!(!panel.retry && panel.saved.is_some());
}
