use super::*;
const TABS: [&str; 7] = [
    "General y HUD",
    "Reproducción de video",
    "Convertir imagen",
    "Windows",
    "Actualizaciones",
    "Imagen y color",
    "Atajos de teclado",
];
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Options {
    pub system: bool,
    pub resize: bool,
    pub confirm: bool,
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
            system: false,
            resize: false,
            confirm: true,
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
        let [a, r, d, z, k, v, ref extra @ ..] = v[..] else {
            return Self::default();
        };
        if !matches!(extra.len(), 0 | 3)
            || extra.iter().any(|v| *v > 1)
            || a > 1
            || r > 1
            || d > 3
            || z > 2
            || k > 2
            || v > 2
        {
            return Self::default();
        }
        Self {
            system: extra.first() == Some(&1),
            resize: extra.get(1) == Some(&1),
            confirm: extra.get(2) != Some(&0),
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
            "controles={} {} {} {} {} {} {} {} {}",
            self.arrows as u8,
            self.resolution as u8,
            self.delay,
            self.zoom,
            self.skip,
            self.step,
            self.system as u8,
            self.resize as u8,
            self.confirm as u8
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
struct Body<'a> {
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
            C::WHITE
        } else if enabled {
            self.t.ink()
        } else {
            self.t.muted()
        };
        let face = if self.t == Theme::Glass && !primary {
            if hot { self.t.high() } else { self.t.low() }
        } else {
            fill
        };
        let face_rect = if enabled && res.is_pointer_button_down_on() {
            r.shrink(1.)
        } else {
            r
        };
        self.ui.painter().rect_filled(face_rect, 9., face);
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
            if on { C::WHITE } else { C::WHITE },
        );
        res.clicked()
    }
    fn segments(&self, r: Rect, id: &str, names: &[&str], idx: &mut usize) {
        let p = self.ui.painter();
        p.rect_filled(r, 8., self.t.ink().gamma_multiply(0.065));
        let cols = names.len().min(6);
        let w = (r.width() - 6.) / cols as f32;
        let h = (r.height() - 6.) / names.len().div_ceil(cols) as f32;
        for (i, name) in names.iter().enumerate() {
            let b = Rect::from_min_size(
                r.min + vec2(3. + w * (i % cols) as f32, 3. + h * (i / cols) as f32),
                vec2(w, h),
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
                        self.a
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
                if i == *idx { C::WHITE } else { self.t.ink() },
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
    pub fn menu(&mut self, ui: &mut Ui) {
        let t = self.settings.theme;
        let mut back = ui.input(|i| i.key_pressed(Key::Escape));
        let mut save = false;
        let mut draft =
            self.settings
                .draft
                .take()
                .unwrap_or((self.settings.options, t, self.hud.tint));
        let v = ui.max_rect();
        let p = ui.painter();
        let top = Rect::from_min_size(v.min, vec2(v.width(), 48.));
        let custom = t == Theme::Glass && !self.full;
        let cap = if custom { 138. } else { 0. };
        if custom {
            hud::caption(ui, v, t.ink(), 152., v.right() - cap);
        }
        if t != Theme::Glass {
            p.rect_filled(top, 0, t.low());
        }
        let b = Rect::from_min_size(v.min + vec2(20., 10.), vec2(128., 28.));
        let res = button(ui, "volver", b);
        p.rect_filled(b, 8, if res.hovered() { t.surface() } else { t.high() });
        hud::glyph(
            ui,
            b.left_center() + vec2(18., 0.),
            "\u{e5c4}",
            16.,
            t.ink(),
        );
        text(
            ui,
            b.left_center() + vec2(34., 0.),
            "Volver al visor",
            13.,
            t.ink(),
        );
        back |= res.clicked();
        if v.width() - cap > 300. {
            text(ui, v.min + vec2(161., 24.), "/", 14., t.muted());
            text(ui, v.min + vec2(180., 24.), "Configuración", 15., t.ink());
        }
        if v.width() - cap > 470. {
            p.text(
                top.right_center() - vec2(20. + cap, 0.),
                egui::Align2::RIGHT_CENTER,
                concat!("RVisor  v", env!("CARGO_PKG_VERSION")),
                egui::FontId::monospace(12.),
                t.muted(),
            );
        }
        ui.add_space(48.);
        egui::ScrollArea::vertical().show(ui, |ui| {
            let wide = v.width() >= 810.;
            let width = (v.width() - if wide { 64. } else { 28. }).min(960.);
            let side = if wide { (width * 0.31).min(298.) } else { 0. };
            let gap = if wide { 32. } else { 0. };
            let top = if wide { 32. } else { 68. };
            let left = (v.width() - width) * 0.5;
            let origin = ui.cursor().min + vec2(left, 0.);
            let rail = Rect::from_min_size(
                origin + vec2(0., if wide { 32. } else { 10. }),
                if wide {
                    vec2(side, 282.)
                } else {
                    vec2(width, 48.)
                },
            );
            let p = ui.painter();
            if t != Theme::Glass {
                p.rect_filled(rail, 12, t.low());
            }
            for (index, i) in [0, 1, 5, 6, 2, 3, 4].into_iter().enumerate() {
                let bw = if wide { side - 16. } else { (width - 16.) / 7. };
                let b = Rect::from_min_size(
                    rail.min
                        + vec2(8., 8.)
                        + if wide {
                            vec2(0., index as f32 * 38.)
                        } else {
                            vec2(index as f32 * bw, 0.)
                        },
                    vec2(bw, 34.),
                );
                let res = button(ui, TABS[i], b).on_hover_text(TABS[i]);
                if res.clicked() {
                    self.settings.tab = i;
                }
                let active = self.settings.tab == i;
                if active || res.hovered() {
                    p.rect_filled(b, 8, t.high());
                }
                if active && wide && t == Theme::Glass {
                    p.rect_filled(
                        Rect::from_center_size(b.left_center() + vec2(2., 0.), vec2(3., 16.)),
                        2,
                        t.accent(draft.2),
                    );
                }
                hud::glyph(
                    ui,
                    if wide {
                        b.left_center() + vec2(19., 0.)
                    } else {
                        b.center()
                    },
                    [
                        "\u{e429}", "\u{e02c}", "\u{e8d4}", "\u{e30a}", "\u{e2c4}", "\u{e40a}",
                        "\u{e312}",
                    ][i],
                    16.,
                    if active { t.accent(draft.2) } else { t.muted() },
                );
                if wide {
                    text(
                        ui,
                        b.left_center() + vec2(38., 0.),
                        TABS[i],
                        13.,
                        if active { t.ink() } else { t.muted() },
                    );
                }
            }
            let tab = self.settings.tab;
            let h = match tab {
                0 => 338.,
                1 => 240.,
                2 => 488.,
                5 => 370.,
                6 => 382.,
                _ => 444.,
            };
            let card =
                Rect::from_min_size(origin + vec2(side + gap, top), vec2(width - side - gap, h));
            p.rect_filled(card, 14, t.surface());
            if t == Theme::Glass {
                p.rect_stroke(
                    card,
                    14,
                    Stroke::new(1., t.edge()),
                    egui::StrokeKind::Inside,
                );
            }
            let pad = if card.width() < 440. { 14. } else { 24. };
            let b = Body {
                ui,
                r: card.shrink2(vec2(pad, 10.)),
                t,
                a: if draft.2 == 0 {
                    hud::PRIMARY
                } else {
                    let c = t.accent(draft.2);
                    if t == Theme::Black {
                        c.gamma_multiply(0.56)
                    } else {
                        c
                    }
                },
            };
            hud::bold(
                ui,
                b.at(0., 24.),
                egui::Align2::LEFT_CENTER,
                [
                    "Apariencia y lienzo",
                    "Reproducción de video",
                    "Convertir imagen",
                    "Windows",
                    "Actualizaciones",
                    "Imagen y color",
                    "Atajos de teclado",
                ][tab],
                16.,
                t.ink(),
            );
            let o = &mut draft.0;
            match tab {
                0 => {
                    let w = b.w();
                    let themes = [Theme::Black, Theme::White];
                    let mut idx = if o.system {
                        2
                    } else {
                        themes.iter().position(|x| *x == draft.1).unwrap_or(3)
                    };
                    let old = idx;
                    if w > 420. {
                        b.label(53., "Tema de interfaz");
                        b.truncate(
                            0.,
                            74.,
                            w - 236.,
                            "El modo oscuro reduce los reflejos.",
                            t.muted(),
                        );
                        b.segments(
                            b.rect(w - 226., 52., 226., 32.),
                            "tema",
                            &["Obsidiana", "Claro", "Sistema"],
                            &mut idx,
                        );
                    } else {
                        b.segments(
                            b.rect(0., 48., w, 34.),
                            "tema",
                            &["Obsidiana", "Claro", "Sistema"],
                            &mut idx,
                        );
                    }
                    if idx != old {
                        o.system = idx == 2;
                        draft.1 = themes[idx.min(1)];
                    }
                    b.rule(104.);
                    b.label(
                        128.,
                        if w > 440. {
                            "Ocultar HUD automáticamente"
                        } else {
                            "Ocultar HUD"
                        },
                    );
                    let tw = (w * 0.25).min(145.);
                    let track = b.rect(w - tw - 50., 127., tw, 28.);
                    let drag =
                        ui.interact(track, ui.scope_id().with("delay"), Sense::click_and_drag());
                    if (drag.dragged() || drag.clicked())
                        && let Some(pos) = drag.interact_pointer_pos()
                    {
                        o.delay =
                            (((pos.x - track.left()) / tw).clamp(0., 1.) * 3.).round() as usize;
                    }
                    p.line_segment(
                        [track.left_center(), track.right_center()],
                        Stroke::new(6., t.ink().gamma_multiply(0.16)),
                    );
                    p.circle_filled(
                        track.left_center() + vec2(tw * o.delay as f32 / 3., 0.),
                        7.,
                        t.accent(draft.2),
                    );
                    p.text(
                        b.at(w, 141.),
                        egui::Align2::RIGHT_CENTER,
                        ["1.0 s", "2.0 s", "5.0 s", "Nunca"][o.delay],
                        egui::FontId::monospace(12.),
                        t.ink(),
                    );
                    b.truncate(
                        0.,
                        151.,
                        w - tw - 64.,
                        "Tiempo de inactividad antes de ocultar los controles.",
                        t.muted(),
                    );
                    b.rule(176.);
                    if b.toggle(206., "Ajustar ventana al abrir archivo", o.resize) {
                        o.resize ^= true;
                    }
                    b.truncate(
                        0.,
                        229.,
                        w - 45.,
                        "Adapta la proporción inicial a la foto o al video.",
                        t.muted(),
                    );
                    b.rule(249.);
                    if b.toggle(278., "Confirmar antes de borrar", o.confirm) {
                        o.confirm ^= true;
                    }
                    b.truncate(
                        0.,
                        301.,
                        w - 45.,
                        "Muestra un aviso antes de mover archivos a la papelera.",
                        t.muted(),
                    );
                }
                1 => {
                    b.hint(54., "Controla los saltos y el volumen con las flechas.");
                    b.rule(78.);
                    b.row(
                        114.,
                        "Salto de video",
                        &["5 s", "10 s", "30 s"],
                        &mut o.skip,
                    );
                    b.row(170., "Volumen", &["2 %", "5 %", "10 %"], &mut o.step);
                }
                5 => {
                    b.row(72., "Zoom", &["Suave", "Medio", "Rápido"], &mut o.zoom);
                    if b.toggle(122., "Flechas de navegación", o.arrows) {
                        o.arrows ^= true;
                    }
                    if b.toggle(172., "Mostrar resolución", o.resolution) {
                        o.resolution ^= true;
                    }
                    b.rule(202.);
                    b.label(227., "Color de acento");
                    for (i, c) in hud::COLORS.iter().enumerate() {
                        let center = b.at(16. + (b.w() - 32.) * i as f32 / 6., 265.);
                        if button(
                            ui,
                            &format!("tint{i}"),
                            Rect::from_center_size(center, Vec2::splat(32.)),
                        )
                        .clicked()
                        {
                            draft.2 = i;
                        }
                        p.circle_filled(center, 10., *c);
                        if i == draft.2 {
                            p.circle_stroke(center, 14., Stroke::new(1.5, t.ink()));
                        }
                    }
                    let mut idx = match draft.1 {
                        Theme::Glass => 1,
                        Theme::Pink => 2,
                        _ => 0,
                    };
                    let old = idx;
                    b.row(320., "Estilo", &["Base", "Glass", "Rosa"], &mut idx);
                    if idx != old {
                        draft.1 = [Theme::Black, Theme::Glass, Theme::Pink][idx];
                        o.system = false;
                    }
                }
                6 => {
                    for (i, (key, title)) in [
                        ("Ctrl+O", "Abrir archivo"),
                        ("Ctrl+D", "Descargar video"),
                        ("Ctrl+K", "Convertir imagen"),
                        ("Espacio", "Reproducir o pausar"),
                        ("← / →", "Anterior o siguiente"),
                        ("Ctrl + ← / →", "Saltar en el video"),
                        ("Z / 0 / 1", "Zoom, ajustar o tamaño real"),
                        ("I / H", "Datos u ocultar HUD"),
                        ("F / Esc", "Pantalla completa o volver"),
                        ("R / S", "Rotar o capturar fotograma"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let y = 62. + i as f32 * 31.;
                        b.label(y, title);
                        p.text(
                            b.at(b.w(), y),
                            egui::Align2::RIGHT_CENTER,
                            *key,
                            egui::FontId::monospace(12.),
                            t.muted(),
                        );
                    }
                }
                _ => {
                    b.hint(
                        54.,
                        [
                            "",
                            "",
                            "Guardá copias sin modificar los originales.",
                            "Preferencias de tu cuenta de Windows.",
                            "Actualizaciones firmadas de GitHub o de un archivo.",
                        ][tab],
                    );
                    b.rule(78.);
                    match tab {
                        2 => self.conversion(&b),
                        3 => self.windows(&b),
                        _ => self.updates(&b),
                    }
                    if !self.settings.error.is_empty() {
                        b.hint(418., &self.settings.error);
                    }
                }
            }
            if matches!(tab, 0 | 1 | 5) {
                if b.action(
                    b.rect(b.w() + pad - 273., h + 14., 124., 40.),
                    "Restablecer",
                    false,
                    true,
                ) {
                    draft = (Options::default(), Theme::Black, 0);
                }
                save = b.action(
                    b.rect(b.w() + pad - 138., h + 14., 138., 40.),
                    "Guardar cambios",
                    true,
                    true,
                );
            }
            ui.allocate_space(vec2(width, top + h + 88.));
        });
        if save {
            (self.settings.options, self.settings.theme, self.hud.tint) = draft;
            let _ = self.log.send(draft.0.save());
            let _ = self.log.send(format!("tema={}", draft.1.name()));
            let _ = self.log.send(format!("acento={}", draft.2));
        }
        if back || save || !self.settings.open {
            self.settings.open = false;
            self.hud.show();
            ui.ctx().request_repaint();
        } else {
            self.settings.draft = Some(draft);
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
        let sources = if c.sources.is_empty() && self.base.is_some() {
            self.path.as_slice()
        } else {
            &c.sources
        };
        let name = match sources {
            [] => "Elegí una o varias imágenes".to_owned(),
            [p] => p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            _ => format!("{} imágenes seleccionadas", sources.len()),
        };
        b.truncate(0., 117., w - 106., &name, b.t.ink());
        if b.action(b.rect(w - 94., 99., 94., 36.), "Elegir…", false, !c.busy) {
            c.busy = true;
            convert::choose(self.bus.clone());
        }
        if c.sources.is_empty() && !sources.is_empty() {
            let [width, height] = self.meta.size;
            b.hint(
                148.,
                &format!("{}    ·    {} × {} px", self.meta.format, width, height),
            );
        }
        if !c.sources.is_empty()
            && self.base.is_some()
            && b.action(
                b.rect(0., 140., 145., 27.),
                "Usar foto abierta",
                false,
                !c.busy,
            )
        {
            c.sources.clear();
            c.status.clear();
            c.last = None;
            return;
        }
        b.segments(
            b.rect(0., 178., w, 100.),
            "formato",
            convert::FORMATS,
            &mut c.format,
        );
        b.row(309., "Tamaño", &["100 %", "50 %", "25 %"], &mut c.scale);
        if convert::FORMATS[c.format] == "JPG" {
            b.row(
                356.,
                "Calidad JPG",
                &["92 %", "80 %", "100 %"],
                &mut c.quality,
            );
        } else {
            b.hint(
                356.,
                match convert::FORMATS[c.format] {
                    "WebP" => "WebP sin pérdida · Sin metadatos",
                    "GIF" => "Admite GIF y WebP animados",
                    "ICO" => "Hasta 256 × 256 px",
                    "PBM" => "Blanco y negro · Fondo blanco",
                    "PGM" => "Escala de grises · Fondo blanco",
                    "PPM" | "HDR" => "Transparencia sobre blanco",
                    "FF" => "Farbfeld · Sin metadatos",
                    _ => "Imagen estática · Sin metadatos",
                },
            );
        }
        if b.action(
            b.rect(0., 390., w, 43.),
            if sources.len() > 1 {
                "Guardar copias…"
            } else {
                "Guardar copia…"
            },
            true,
            !c.busy && !sources.is_empty(),
        ) {
            c.save(sources.to_vec(), self.bus.clone());
        }
        if let Some(last) = &c.last {
            if b.action(
                b.rect(0., 436., w, 31.),
                "Abrir copia guardada",
                false,
                !c.busy,
            ) {
                self.settings.open = false;
                self.bus.send(Event::Open(last.clone()));
            }
        } else {
            b.hint(
                452.,
                if c.status.is_empty() {
                    if convert::FORMATS[c.format] == "JPG" {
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
        hud::glyph(b.ui, b.at(27., 142.), "\u{e2c4}", 22., b.a);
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
        if b.toggle(
            211.,
            if u.automatic {
                "Actualizar y reiniciar automáticamente"
            } else {
                "Buscar actualizaciones"
            },
            !u.disabled,
        ) {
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
            resize: true,
            system: true,
            confirm: false,
            zoom: 2,
            delay: 3,
            ..Default::default()
        };
        assert_eq!(Options::parse(o.save().trim_start_matches("controles=")), o);
        assert_eq!(Options::parse("1 1 9 1 1 1"), Options::default());
        assert!(Options::parse("1 1 2 1 1 1").confirm);
    }
}
