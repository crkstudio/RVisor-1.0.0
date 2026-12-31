use super::*;
use std::{fs::OpenOptions, io::Write};
pub fn start(bench: bool, bus: Bus) -> Sender<String> {
    let (tx, rx) = mpsc::channel::<String>();
    thread::spawn(move || {
        let dir = local();
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("visor.log");
        let accent = dir.join("acento-ui.txt");
        if let Some(t) = std::fs::read_to_string(&accent)
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
        {
            bus.send(Event::Tint(t));
        }
        bus.send(Event::GlassAllowed(glass::allowed()));
        let theme = dir.join("tema-ui.txt");
        if let Ok(name) = std::fs::read_to_string(&theme) {
            bus.send(Event::Theme(settings::Theme::parse(&name)));
        }
        let prefs = dir.join("controles.txt");
        if let Ok(data) = std::fs::read_to_string(&prefs) {
            bus.send(Event::Options(settings::Options::parse(&data)));
        }
        for msg in rx {
            if msg == "vidrio?" || msg == "inicio?" || msg == "tema=Liquid Glass" {
                bus.send(Event::GlassAllowed(glass::allowed()));
                if msg == "vidrio?" {
                    continue;
                }
            }
            if let Some(data) = msg.strip_prefix("controles=") {
                if std::fs::write(&prefs, data).is_err() {
                    bus.send(Event::SettingsError("No se guardaron los controles".into()));
                }
                continue;
            }
            if let Some(name) = msg.strip_prefix("tema=") {
                if std::fs::write(&theme, name).is_err() {
                    bus.send(Event::SettingsError("No se pudo guardar el tema.".into()));
                }
                continue;
            }
            if msg == "inicio?" || msg == "inicio=true" || msg == "inicio=false" {
                let change = msg.strip_prefix("inicio=").map(|v| v == "true");
                bus.send(Event::Startup(settings::startup(change).ok()));
                continue;
            }
            if msg == "predeterminada" {
                if !settings::defaults() {
                    bus.send(Event::SettingsError(
                        "No se pudo abrir Configuración.".into(),
                    ));
                }
                continue;
            }
            if let Some(value) = msg.strip_prefix("acento=") {
                let _ = std::fs::write(&accent, value);
                continue;
            }
            if bench {
                let _ = writeln!(std::io::stdout(), "{msg}");
            }
            if path.metadata().is_ok_and(|m| m.len() > 1024 * 1024) {
                let _ = std::fs::rename(&path, dir.join("visor.1.log"));
            }
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
                let t = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let _ = writeln!(f, "{t} {msg}");
            }
        }
    });
    tx
}
