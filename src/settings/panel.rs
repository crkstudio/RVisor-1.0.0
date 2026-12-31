use super::*;
const TABS: [&str; 5] = [
    "Apariencia",
    "Controles",
    "Convertir",
    "Windows",
    "Actualizar",
];
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Options {
    pub arrows: bool,
    pub resolution: bool,
    delay: usize,
    zoom: usize,
    skip: usize,
    step: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            arrows: true,
            resolution: true,
            delay: 1,
            zoom: 1,
            skip: 0,
            step: 1,
        }
    }
}
impl Options {
    pub fn parse(s: &str) -> Self {
        let Ok(v) = s
            .split_whitespace()
            .map(str::parse::<usize>)
            .collect::<std::result::Result<Vec<_>, _>>()
        else {
            return Self::default();
        };
        let [a, r, d, z, k, v] = v[..] else {
            return Self::default();
        };
        if a > 1 || r > 1 || d > 3 || z > 2 || k > 2 || v > 2 {
            return Self::default();
        }
        Self {
            arrows: a != 0,
            resolution: r != 0,
            delay: d,
            zoom: z,
            skip: k,
            step: v,
        }
    }
    fn save(self) -> String {
        format!(
            "controles={} {} {} {} {} {}",
            self.arrows as u8, self.resolution as u8, self.delay, self.zoom, self.skip, self.step
        )
    }
    pub fn seconds(self) -> u64 {
        [1, 2, 5, 0][self.delay]
    }
    pub fn speed(self) -> f32 {
        [0.0015, 0.003, 0.005][self.zoom]
    }
    pub fn seek(self) -> f64 {
        [5., 10., 30.][self.skip]
    }
    pub fn volume(self) -> i32 {
        [2, 5, 10][self.step]
    }
}
fn icon(ui: &Ui, c: Pos2, i: usize, col: C) {
    let p = ui.painter();
    let s = Stroke::new(1.65, col);
    let line = |points: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            points.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
            s,
        ));
    };
    match i {
        0 => {
            p.circle_stroke(c, 8., s);
            for (x, y) in [(-4., 0.), (0., -4.), (4., 0.)] {
                p.circle_filled(c + vec2(x, y), 1.45, col);
            }
            line(&[(0., 8.), (0., 4.), (5., 4.)]);
        }
        1 => {
            for (y, x) in [(-5., -3.), (1., 4.), (7., -1.)] {
                p.line_segment([c + vec2(-8., y), c + vec2(8., y)], s);
                p.circle_filled(c + vec2(x, y), 2.3, col);
            }
        }
        2 => {
            line(&[(-8., -4.), (8., -4.), (4., -8.)]);
            line(&[(8., 4.), (-8., 4.), (-4., 8.)]);
        }
        3 => {
            for x in [-4.5, 4.5] {
                for y in [-4.5, 4.5] {
                    p.rect_filled(
                        Rect::from_center_size(c + vec2(x, y), Vec2::splat(7.)),
                        1.,
                        col,
                    );
                }
            }
        }
        _ => {
            p.circle_stroke(c, 9., s);
            line(&[(0., -5.), (0., 4.)]);
            line(&[(-4., 0.), (0., 4.), (4., 0.)]);
        }
    }
}
struct Body<'a> {
    glass: bool,
    ui: &'a Ui,
    r: Rect,
    t: Theme,
    a: C,
}
impl Body<'_> {
    fn w(&self) -> f32 {
        self.r.width()
    }
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.r.min + vec2(x, y)
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w, h))
    }
    fn label(&self, y: f32, s: &str) {
        text(self.ui, self.at(0., y), s, 14., self.t.ink());
    }
    fn hint(&self, y: f32, s: &str) {
        self.truncate(0., y, self.w(), s, self.t.muted());
    }
    fn truncate(&self, x: f32, y: f32, w: f32, s: &str, color: C) {
        let mut job = egui::text::LayoutJob::simple_singleline(
            s.to_owned(),
            egui::FontId::proportional(13.),
            color,
        );
        job.wrap.max_width = w;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let p = self.ui.painter();
        let g = p.layout_job(job);
        p.galley(self.at(x, y - g.size().y / 2.), g, color);
    }
    fn action(&self, r: Rect, name: &str, primary: bool, enabled: bool) -> bool {
        let res = button(self.ui, name, r);
        let hot = res.hovered() && enabled;
        let fill = if primary {
            self.a.gamma_multiply(if enabled {
                if hot { 0.84 } else { 1. }
            } else {
                0.28
            })
        } else {
            self.t.ink().gamma_multiply(if hot { 0.16 } else { 0.08 })
        };
        let ink = if primary && enabled {
            self.t.bg()
        } else if enabled {
            self.t.ink()
        } else {
            self.t.muted()
        };
        if self.glass {
            crate::glass::button(
                self.ui.painter(),
                r,
                fill,
                res.is_pointer_button_down_on() && enabled,
                1.,
            );
        } else {
            self.ui.painter().rect_filled(r, 11., fill);
        }
        self.ui.painter().text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            name,
            egui::FontId::proportional(14.),
            ink,
        );
        enabled && res.clicked()
    }
    fn toggle(&self, y: f32, name: &str, on: bool) -> bool {
        let rect = self.rect(0., y - 20., self.w(), 40.);
        let switch = self.rect(self.w() - 43., y - 12., 42., 24.);
        let res = button(self.ui, name, rect);
        let p = self.ui.painter();
        self.label(y, name);
        p.rect_filled(
            switch,
            12.,
            if on {
                self.a
            } else {
                self.t.muted().gamma_multiply(0.35)
            },
        );
        p.circle_filled(
            switch.center() + vec2(if on { 9. } else { -9. }, 0.),
            if res.hovered() { 10. } else { 9. },
            if on { self.t.bg() } else { C::WHITE },
        );
        res.clicked()
    }
    fn segments(&self, r: Rect, id: &str, names: &[&str], idx: &mut usize) {
        let p = self.ui.painter();
        p.rect_filled(r, 11., self.t.ink().gamma_multiply(0.065));
        let w = (r.width() - 6.) / names.len() as f32;
        for (i, name) in names.iter().enumerate() {
            let b = Rect::from_min_size(
                r.min + vec2(3. + w * i as f32, 3.),
                vec2(w, r.height() - 6.),
            );
            let res = button(self.ui, &format!("{id}{i}"), b);
            if res.clicked() {
                *idx = i;
            }
            if i == *idx || res.hovered() {
                p.rect_filled(
                    b,
                    8.,
                    if i == *idx {
                        self.a.gamma_multiply(0.18)
                    } else {
                        self.t.ink().gamma_multiply(0.08)
                    },
                );
            }
            p.text(
                b.center(),
                egui::Align2::CENTER_CENTER,
                *name,
                egui::FontId::proportional(if w < 55. { 11. } else { 13. }),
                if i == *idx { self.a } else { self.t.ink() },
            );
        }
    }
    fn row(&self, y: f32, name: &str, choices: &[&str], idx: &mut usize) {
        text(
            self.ui,
            self.at(0., y),
            name,
            if self.w() < 365. { 12. } else { 14. },
            self.t.ink(),
        );
        let width = (self.w() - 105.).min(240.);
        self.segments(
            self.rect(self.w() - width, y - 18., width, 36.),
            name,
            choices,
            idx,
        );
    }
    fn rule(&self, y: f32) {
        self.ui.painter().line_segment(
            [self.at(0., y), self.at(self.w(), y)],
            Stroke::new(1., self.t.ink().gamma_multiply(0.1)),
        );
    }
}
impl App {
    pub fn menu(&mut self, ui: &Ui) {
        let t = self.panel_theme();
        let ink = t.ink();
        let accent = t.accent(self.hud.tint);
        let w = (ui.max_rect().width() - 56.).clamp(290., 686.);
        let wide = w >= 548.;
        let side = if wide { 174. } else { 0. };
        let top: f32 = if wide { 0. } else { 54. };
        let mut close = false;
        let fill = match t {
            _ if self.glass.layer.is_some() => C::TRANSPARENT,
            Theme::Black => C::from_rgb(24, 25, 30),
            _ => t.surface(),
        };
        let modal = egui::Modal::new(egui::Id::unique("ajustes"))
            .frame(
                egui::Frame::new()
                    .corner_radius(if self.glass.layer.is_some() { 30. } else { 24. })
                    .fill(fill)
                    .stroke(Stroke::new(1., t.edge()))
                    .inner_margin(16),
            )
            .backdrop_color(C::from_black_alpha(125))
            .show(ui.ctx(), |ui| {
                ui.set_width(w);
                ui.set_height((426. + top).min((ui.ctx().content_rect().height() - 52.).max(135.)));
                let slot = self
                    .glass
                    .layer
                    .map(|l| (l, ui.painter().add(egui::Shape::Noop)));
                egui::ScrollArea::vertical()
                    .max_height((ui.ctx().content_rect().height() - 52.).max(135.))
                    .show(ui, |ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(w, 426. + top), Sense::hover());
                        let p = ui.painter();
                        let at = |x, y| r.min + vec2(x, y);
                        if wide {
                            let rail = Rect::from_min_size(r.min, vec2(side, 426.));
                            p.rect_filled(rail, 17., ink.gamma_multiply(0.04));
                            gear(ui, at(26., 30.), accent);
                            text(ui, at(47., 30.), "Ajustes", 20., ink);
                            text(
                                ui,
                                at(20., 398.),
                                concat!("Visor   /   ", env!("CARGO_PKG_VERSION")),
                                13.,
                                t.muted(),
                            );
                        }
                        for (i, name) in TABS.iter().enumerate() {
                            let b = if wide {
                                Rect::from_min_size(
                                    at(8., 68. + i as f32 * 47.),
                                    vec2(side - 16., 41.),
                                )
                            } else {
                                Rect::from_min_size(
                                    at(i as f32 * w / 5., 0.),
                                    vec2(w / 5. - 3., 40.),
                                )
                            };
                            let res = button(ui, &format!("tab{i}"), b).on_hover_text(*name);
                            if res.clicked() {
                                self.settings.tab = i;
                            }
                            let active = self.settings.tab == i;
                            let col = if active { accent } else { t.muted() };
                            if active || res.hovered() {
                                p.rect_filled(
                                    b,
                                    11.,
                                    if active {
                                        accent.gamma_multiply(0.14)
                                    } else {
                                        ink.gamma_multiply(0.06)
                                    },
                                );
                            }
                            icon(
                                ui,
                                if wide {
                                    b.left_center() + vec2(20., 0.)
                                } else {
                                    b.center()
                                },
                                i,
                                col,
                            );
                            if wide {
                                text(ui, b.left_center() + vec2(41., 0.), name, 15., col);
                            }
                        }
                        let tab = self.settings.tab;
                        let left = if wide { side + 27. } else { 6. };
                        let body = Body {
                            glass: self.glass.layer.is_some(),
                            ui,
                            r: Rect::from_min_max(at(left, top), r.right_bottom() - vec2(9., 0.)),
                            t,
                            a: accent,
                        };
                        let x = body.at(body.w() - 14., 25.);
                        let res = button(ui, "cerrar", Rect::from_center_size(x, Vec2::splat(32.)));
                        if res.clicked() {
                            close = true;
                        }
                        p.circle_filled(
                            x,
                            15.,
                            ink.gamma_multiply(if res.hovered() { 0.16 } else { 0.07 }),
                        );
                        for dy in [-4.5, 4.5] {
                            let d = vec2(4.5, dy);
                            p.line_segment([x - d, x + d], Stroke::new(1.6, ink));
                        }
                        text(
                            ui,
                            body.at(0., 24.),
                            [
                                "Apariencia",
                                "Controles",
                                "Convertir imagen",
                                "Windows",
                                "Actualizaciones",
                            ][tab],
                            23.,
                            ink,
                        );
                        body.hint(
                            54.,
                            [
                                "Personalizá el visor a tu gusto.",
                                "Ajustá la navegación y la reproducción.",
                                "Guardá una copia sin modificar el original.",
                                "Preferencias de tu cuenta de Windows.",
                                "Actualizaciones firmadas de GitHub o de un archivo.",
                            ][tab],
                        );
                        body.rule(78.);
                        let before = self.settings.options;
                        match tab {
                            0 => self.appearance(&body),
                            1 => self.controls(&body),
                            2 => self.conversion(&body),
                            3 => self.windows(&body),
                            _ => self.updates(&body),
                        }
                        if self.settings.options != before {
                            let _ = self.log.send(self.settings.options.save());
                        }
                        if !self.settings.error.is_empty() {
                            body.hint(414., &self.settings.error);
                        }
                    });
                if let Some((l, s)) = slot {
                    ui.painter()
                        .set(s, l.shape(ui.min_rect().expand(16.), 30., 1.));
                }
            });
        if close || modal.should_close() {
            self.settings.open = false;
            self.hud.show();
            ui.ctx().request_repaint();
        }
    }
    fn appearance(&mut self, b: &Body) {
        let w = b.w();
        let t = b.t;
        b.label(105., "Tema");
        let tw = (w - 36.) / 4.;
        for (i, theme) in [Theme::White, Theme::Black, Theme::Glass, Theme::Pink]
            .into_iter()
            .enumerate()
        {
            let rect = b.rect(3. + (tw + 10.) * i as f32, 130., tw, 76.);
            if tile(
                b.ui,
                rect,
                theme,
                self.settings.theme == theme,
                if self.settings.theme == theme {
                    b.a
                } else {
                    t.ink()
                },
            ) {
                self.settings.theme = theme;
                let _ = self.log.send(format!("tema={}", theme.name()));
            }
        }
        b.label(265., "Color de acento");
        for (i, col) in hud::COLORS.iter().enumerate() {
            let c = b.at(17. + (w - 34.) / 6. * i as f32, 300.);
            let res = button(
                b.ui,
                &format!("acento{i}"),
                Rect::from_center_size(c, Vec2::splat(34.)),
            );
            if res.clicked() {
                self.hud.tint = i;
                let _ = self.log.send(format!("acento={i}"));
            }
            let p = b.ui.painter();
            p.circle_filled(c, if res.hovered() { 13. } else { 11. }, *col);
            p.circle_stroke(c, 11., Stroke::new(1., t.edge()));
            if self.hud.tint == i {
                p.circle_stroke(c, 15., Stroke::new(1.8, t.ink()));
            }
        }
        b.rule(337.);
        if b.toggle(373., "Mostrar resolución", self.settings.options.resolution) {
            self.settings.options.resolution ^= true;
        }
    }
    fn controls(&mut self, b: &Body) {
        let o = &mut self.settings.options;
        b.row(
            111.,
            "Ocultar barra",
            &["1 s", "2 s", "5 s", "Nunca"],
            &mut o.delay,
        );
        b.row(162., "Zoom", &["Suave", "Medio", "Rápido"], &mut o.zoom);
        if b.toggle(209., "Flechas de navegación", o.arrows) {
            o.arrows ^= true;
        }
        b.rule(236.);
        b.row(
            266.,
            "Salto de video",
            &["5 s", "10 s", "30 s"],
            &mut o.skip,
        );
        b.row(315., "Volumen", &["2 %", "5 %", "10 %"], &mut o.step);
        if b.action(
            b.rect(0., 361., b.w(), 38.),
            "Restablecer controles",
            false,
            true,
        ) {
            *o = Options::default();
        }
    }
    fn windows(&mut self, b: &Body) {
        let enabled = self.settings.enabled == Some(true);
        if b.toggle(120., "Abrir al iniciar Windows", enabled) && self.settings.enabled.is_some() {
            self.settings.enabled = None;
            let _ = self.log.send(format!("inicio={}", !enabled));
        }
        b.hint(152., "Solo se aplica a tu sesión.");
        b.rule(188.);
        b.label(222., "Aplicación predeterminada");
        b.hint(253., "Elegí las extensiones en Configuración.");
        if b.action(
            b.rect(0., 283., b.w(), 41.),
            "Abrir configuración de Windows",
            true,
            true,
        ) {
            let _ = self.log.send("predeterminada".into());
        }
    }
    fn conversion(&mut self, b: &Body) {
        let w = b.w();
        let c = &mut self.settings.convert;
        let source = c
            .source
            .as_ref()
            .or_else(|| self.path.as_ref().filter(|_| self.base.is_some()));
        let name = source
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy());
        b.truncate(
            0.,
            117.,
            w - 106.,
            name.as_deref().unwrap_or("Elegí una foto"),
            b.t.ink(),
        );
        if b.action(b.rect(w - 94., 99., 94., 36.), "Elegir…", false, !c.busy) {
            c.busy = true;
            convert::choose(self.bus.clone());
        }
        if c.source.is_none() && source.is_some() {
            let [width, height] = self.meta.size;
            b.hint(
                148.,
                &format!("{}    ·    {} × {} px", self.meta.format, width, height),
            );
        }
        if c.source.is_some()
            && self.base.is_some()
            && b.action(
                b.rect(0., 140., 145., 27.),
                "Usar foto abierta",
                false,
                !c.busy,
            )
        {
            c.source = None;
            c.status.clear();
            c.last = None;
            return;
        }
        b.segments(
            b.rect(0., 178., w, 40.),
            "formato",
            &["PNG", "JPG", "WebP", "BMP", "TIFF"],
            &mut c.format,
        );
        b.row(249., "Tamaño", &["100 %", "50 %", "25 %"], &mut c.scale);
        if c.format == 1 {
            b.row(
                296.,
                "Calidad JPG",
                &["92 %", "80 %", "100 %"],
                &mut c.quality,
            );
        } else {
            b.hint(
                296.,
                if c.format == 2 {
                    "WebP sin pérdida · Sin metadatos"
                } else {
                    "Foto estática · Sin metadatos"
                },
            );
        }
        if b.action(
            b.rect(0., 330., w, 43.),
            "Guardar copia…",
            true,
            !c.busy && source.is_some(),
        ) && let Some(src) = source.cloned()
        {
            c.save(src, self.bus.clone());
        }
        if let Some(last) = &c.last {
            if b.action(
                b.rect(0., 380., w, 31.),
                "Abrir copia guardada",
                false,
                !c.busy,
            ) {
                self.settings.open = false;
                self.bus.send(Event::Open(last.clone()));
            }
        } else {
            b.hint(
                396.,
                if c.status.is_empty() {
                    if c.format == 1 {
                        "Transparencia sobre blanco · Sin metadatos"
                    } else {
                        "Conversión local   ·   Ctrl + E"
                    }
                } else {
                    &c.status
                },
            );
        }
    }
    fn updates(&mut self, b: &Body) {
        let u = &mut self.settings.update;
        let r = b.rect(0., 100., b.w(), 86.);
        b.ui.painter().rect_filled(r, 16., b.a.gamma_multiply(0.08));
        icon(b.ui, b.at(27., 142.), 4, b.a);
        text(
            b.ui,
            b.at(50., 130.),
            concat!("Visor  ", env!("CARGO_PKG_VERSION")),
            19.,
            b.t.ink(),
        );
        text(
            b.ui,
            b.at(50., 155.),
            "Windows x64  ·  Versión instalada",
            13.,
            b.t.muted(),
        );
        if b.toggle(211., "Buscar al iniciar", !u.disabled) {
            u.toggle();
        }
        let idle = !u.busy && !u.searching;
        let half = (b.w() - 8.) / 2.;
        if b.action(
            b.rect(0., 241., half, 38.),
            if u.searching {
                "Buscando…"
            } else {
                "Buscar ahora"
            },
            false,
            idle && u.ready.is_none(),
        ) {
            u.search(self.bus.clone(), true);
        }
        if b.action(
            b.rect(half + 8., 241., half, 38.),
            "Archivo .visor",
            false,
            idle,
        ) {
            u.choose(self.bus.clone());
        }
        b.hint(
            305.,
            if u.message.is_empty() {
                "GitHub Releases  ·  RVisor"
            } else {
                &u.message
            },
        );
        if u.ready.is_some() {
            if b.action(
                b.rect(0., 335., b.w(), 42.),
                "Cerrar Visor e instalar",
                true,
                idle && !self.settings.convert.busy && !self.downloads.busy,
            ) {
                u.install(self.bus.clone());
            }
        } else if let Some(v) = u.available() {
            if b.action(
                b.rect(0., 335., b.w(), 42.),
                &format!("Descargar Visor {v}"),
                true,
                idle,
            ) {
                u.download(self.bus.clone());
            }
        }
        b.hint(396., "Se verifica la firma antes de instalar.");
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opciones() {
        let o = Options {
            zoom: 2,
            delay: 3,
            ..Default::default()
        };
        assert_eq!(Options::parse(o.save().trim_start_matches("controles=")), o);
        assert_eq!(Options::parse("1 1 9 1 1 1"), Options::default());
    }
}
