use super::*;
use egui::{Align2, Color32 as Color, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use std::time::Duration;

pub const COLORS: [Color; 7] = [
    Color::from_rgb(116, 228, 201),
    Color::from_rgb(138, 196, 255),
    Color::from_rgb(198, 166, 255),
    Color::from_rgb(255, 156, 178),
    Color::from_rgb(255, 200, 118),
    Color::from_rgb(199, 235, 133),
    Color::WHITE,
];
pub struct Hud {
    last: Instant,
    pub tint: usize,
}
pub fn hit(rect: Rect, p: Pos2) -> bool {
    p.y < rect.top() + 72.
        || p.y > rect.bottom() - 84.
        || ((p.y - rect.center().y).abs() < 48.
            && (p.x < rect.left() + 78. || p.x > rect.right() - 78.))
}
impl Hud {
    pub fn new() -> Self {
        Self {
            last: Instant::now(),
            tint: 0,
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
        let alpha = (1. - (elapsed.as_secs_f32() - seconds as f32) / 0.24).max(0.);
        if alpha > 0. {
            ui.ctx().request_repaint();
        }
        alpha
    }
}
struct Bar<'a> {
    glass: Option<crate::glass::Layer>,
    ui: &'a Ui,
    alpha: f32,
    theme: settings::Theme,
    tint: Color,
}
impl Bar<'_> {
    fn color(&self, c: Color) -> Color {
        c.gamma_multiply(self.alpha)
    }
    fn text(&self, pos: Pos2, text: impl ToString, size: f32, c: Color) {
        self.ui.painter().text(
            pos,
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(size),
            self.color(c),
        );
    }
    fn panel(&self, r: Rect) {
        if let Some(layer) = self.glass {
            self.ui.painter().add(layer.shape(r, 27., self.alpha));
            return;
        }
        let p = self.ui.painter();
        p.rect_filled(r, 16., self.color(self.theme.surface()));
        if self.theme == settings::Theme::Glass {
            p.line_segment(
                [r.left_top() + vec2(16., 1.), r.right_top() + vec2(-16., 1.)],
                Stroke::new(1.4, self.color(Color::from_white_alpha(120))),
            );
            p.rect_stroke(
                r.shrink(2.),
                14.,
                Stroke::new(1., self.color(Color::from_white_alpha(25))),
                egui::StrokeKind::Inside,
            );
        }
        p.rect_stroke(
            r,
            16.,
            Stroke::new(1., self.color(self.theme.edge())),
            egui::StrokeKind::Inside,
        );
    }
    fn button(&self, id: &str, r: Rect, caption: &str) -> bool {
        let response = self
            .ui
            .interact(r, self.ui.scope_id().with(id), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let c = if response.hovered() {
            if self.glass.is_some() {
                crate::glass::button(
                    self.ui.painter(),
                    r,
                    self.color(self.theme.ink().gamma_multiply(0.12)),
                    response.is_pointer_button_down_on(),
                    self.alpha,
                );
            } else {
                self.ui.painter().rect_filled(
                    r,
                    9.,
                    self.color(self.theme.ink().gamma_multiply(0.1)),
                );
            }
            self.tint
        } else {
            self.theme.ink()
        };
        self.text(r.center(), caption, 14., c);
        response.clicked()
    }
    fn slider(&self, id: &str, r: Rect, f: f32) -> Option<f32> {
        let res = self
            .ui
            .interact(r, self.ui.scope_id().with(id), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let p = self.ui.painter();
        let left = r.left_center();
        let knob = pos2(left.x + r.width() * f.clamp(0., 1.), left.y);
        p.line_segment(
            [left, r.right_center()],
            Stroke::new(4., self.color(self.theme.ink().gamma_multiply(0.3))),
        );
        p.line_segment([left, knob], Stroke::new(4., self.color(self.tint)));
        p.circle_filled(
            knob,
            if res.hovered() { 7. } else { 5. },
            self.color(self.tint),
        );
        if res.clicked() || res.dragged() {
            res.interact_pointer_pos()
                .map(|p| ((p.x - left.x) / r.width()).clamp(0., 1.))
        } else {
            None
        }
    }
}
fn clock(t: f64) -> String {
    let t = t as u64;
    format!("{}:{:02}", t / 60, t % 60)
}
impl App {
    pub fn overlay(&mut self, ui: &Ui, alpha: f32) {
        if self.path.is_none() {
            self.settings_gear(ui, ui.max_rect().right_top() + vec2(-38., 38.), 1., true);
            return;
        }

        if alpha == 0. {
            if self.is_video {
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            }
            return;
        }
        let rect = ui.max_rect();
        let center = rect.center();
        let bar = Bar {
            glass: self.glass.layer,
            ui,
            alpha,
            theme: self.panel_theme(),
            tint: self.panel_theme().accent(self.hud.tint),
        };
        let pos = self
            .folder
            .iter()
            .position(|f| Some(f) == self.path.as_ref());
        for dir in [-1isize, 1] {
            if !self.settings.options.arrows {
                break;
            }
            let enabled = pos.is_some_and(|i| i.wrapping_add_signed(dir) < self.folder.len());
            let sign = dir as f32;
            let c = center + vec2((rect.width() * 0.5 - 40.) * sign, 0.);
            let r = Rect::from_center_size(c, vec2(48., 76.));
            let response = ui.interact(
                r,
                ui.scope_id().with(dir),
                if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            let hover = enabled && response.hovered();
            bar.panel(r);
            let color = if !enabled {
                bar.theme.ink().gamma_multiply(0.33)
            } else if hover {
                bar.tint
            } else {
                bar.theme.ink()
            };
            ui.painter().add(egui::Shape::line(
                vec![
                    c + vec2(-6. * sign, -13.),
                    c + vec2(6. * sign, 0.),
                    c + vec2(-6. * sign, 13.),
                ],
                Stroke::new(3.2, bar.color(color)),
            ));
            if enabled
                && response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
            {
                self.navigate(dir);
                return;
            }
        }
        let width = (rect.width() - 32.).min(750.);
        let top = Rect::from_center_size(pos2(center.x, rect.top() + 38.), vec2(width, 44.));
        bar.panel(top);
        let [w, h] = if self.is_video {
            self.video.state.size
        } else {
            self.meta.size
        };
        let index = pos.map_or_else(
            || "…".to_string(),
            |i| format!("{}/{}", i + 1, self.folder.len()),
        );
        let details = if w == 0 || !self.settings.options.resolution {
            index
        } else {
            format!("{w} × {h}    ·    {index}")
        };
        let font = FontId::proportional(13.);
        let galley = ui
            .painter()
            .layout_no_wrap(details, font, bar.color(bar.theme.muted()));
        self.settings_gear(ui, top.right_center() - vec2(23., 0.), alpha, false);
        let x = top.right() - 48. - galley.size().x;
        ui.painter().galley(
            pos2(x, top.center().y - galley.size().y / 2.),
            galley,
            bar.theme.ink(),
        );
        let color_center = top.left_center() + vec2(23., 0.);
        if bar.button(
            "acento",
            Rect::from_center_size(color_center, vec2(30., 30.)),
            "",
        ) {
            self.hud.tint = (self.hud.tint + 1) % COLORS.len();
            let _ = self.log.send(format!("acento={}", self.hud.tint));
        }
        ui.painter()
            .circle_filled(color_center, 7., bar.color(bar.tint));
        let name = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .unwrap_or_default()
            .to_string_lossy();
        let left = top.left() + 43.;
        let r = Rect::from_min_max(
            pos2(left, top.top()),
            pos2((x - 14.).max(left), top.bottom()),
        );
        let mut job = egui::text::LayoutJob::simple_singleline(
            name.into_owned(),
            FontId::proportional(15.),
            bar.color(bar.theme.ink()),
        );
        job.wrap.max_width = r.width();
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let g = ui.painter().layout_job(job);
        ui.painter().galley(
            pos2(left, r.center().y - g.size().y / 2.),
            g,
            bar.theme.ink(),
        );
        if !self.meta.camera.is_empty() {
            ui.interact(r, ui.scope_id().with("exif"), Sense::hover())
                .on_hover_text(&self.meta.camera);
        }
        if !self.error.is_empty() {
            return;
        }
        let bottom = pos2(center.x, rect.bottom() - 44.);
        if self.is_video {
            let r = Rect::from_center_size(bottom, vec2(width.min(710.), 54.));
            bar.panel(r);
            let left = r.left();
            let y = bottom.y;
            let right = r.right();
            let button = |x, w| Rect::from_center_size(pos2(x, y), vec2(w, 34.));
            let s = &self.video.state;
            let c = button(left + 28., 36.);
            if bar.button("play", c, "") {
                self.video.send(video::Action::Pause)
            }
            let p = ui.painter();
            let mid = c.center();
            if s.paused {
                p.add(egui::Shape::convex_polygon(
                    vec![
                        mid + vec2(-5., -9.),
                        mid + vec2(9., 0.),
                        mid + vec2(-5., 9.),
                    ],
                    bar.color(bar.tint),
                    Stroke::NONE,
                ));
            } else {
                for x in [-4., 4.] {
                    p.rect_filled(
                        Rect::from_center_size(mid + vec2(x, 0.), vec2(4., 17.)),
                        1.,
                        bar.color(bar.tint),
                    );
                }
            }
            let vw = if width < 490. { 46. } else { 86. };
            let end = right - vw - 72.;
            bar.text(pos2(left + 75., y), clock(s.time), 13., bar.theme.ink());
            bar.text(pos2(end - 30., y), clock(s.duration), 13., bar.theme.ink());
            let progress = Rect::from_min_max(pos2(left + 107., y - 15.), pos2(end - 61., y + 15.));
            if let Some(v) = bar.slider("avance", progress, (s.time / s.duration.max(0.01)) as f32)
            {
                self.video
                    .send(video::Action::Seek(s.duration * v as f64, true));
            }
            if bar.button(
                "silencio",
                button(end + 16., 50.),
                &if s.mute {
                    "Mudo".into()
                } else {
                    format!("{}%", s.volume)
                },
            ) {
                self.video.send(video::Action::Mute);
            }
            if let Some(v) = bar.slider(
                "volumen",
                button(right - 19. - vw / 2., vw),
                if s.mute { 0. } else { s.volume as f32 / 100. },
            ) {
                self.video
                    .send(video::Action::SetVolume((v * 100.).round() as i32));
            }
        } else if self.tex.is_some() {
            let r = Rect::from_center_size(bottom, vec2(318., 52.));
            bar.panel(r);
            let button = |x, w| Rect::from_center_size(r.left_center() + vec2(x, 0.), vec2(w, 34.));
            for (x, id, label, factor) in [(26., "menos", "−", 0.8), (124., "mas", "+", 1.25)] {
                if bar.button(id, button(x, 34.), label) {
                    let z = (self.scale * factor).clamp(0.001, 64.);
                    self.offset *= z / self.scale;
                    self.zoom = Some(z);
                }
            }
            if bar.button(
                "real",
                button(75., 62.),
                &format!("{:.0}%", 100. * self.scale),
            ) {
                self.zoom = Some(1.);
                self.offset = Vec2::ZERO;
            }
            ui.painter().line_segment(
                [bottom + vec2(-8., -10.), bottom + vec2(-8., 10.)],
                Stroke::new(1., bar.color(bar.theme.edge())),
            );
            if bar.button("ajuste", button(195., 72.), "Ajustar") {
                self.zoom = None;
                self.offset = Vec2::ZERO;
            }
            if bar.button("rotar", button(272., 74.), "Rotar") {
                self.rotation = (self.rotation + 1) % 4;
                self.zoom = None;
                self.offset = Vec2::ZERO;
            }
        }
    }
}
