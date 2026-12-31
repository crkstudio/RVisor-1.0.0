#![windows_subsystem = "windows"]
mod args;
mod render;
use anyhow::{Context, Result, bail};
use eframe::egui;
use libmpv2::{Mpv, events::Event};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    sync::{Arc, mpsc},
    time::Instant,
};
use windows::{
    Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
    core::{HSTRING, w},
};

struct Demo {
    gl: bool,
    toggle: mpsc::Sender<bool>,
    worker: Option<std::thread::JoinHandle<()>>,
    status: mpsc::Receiver<String>,
    text: String,
}
fn init(cc: &eframe::CreationContext<'_>, args: args::Args, start: Instant) -> Result<Demo> {
    let RawWindowHandle::Win32(win) = cc.window_handle()?.as_raw() else {
        bail!("Se requiere Windows")
    };
    let mpv = Arc::new(Mpv::with_initializer(|m| {
        for (k, v) in [
            ("config", "no"),
            ("access-references", "no"),
            ("load-scripts", "no"),
            ("ytdl", "no"),
            ("sub-auto", "no"),
            ("audio-file-auto", "no"),
            ("hwdec", "auto-safe"),
            ("keep-open", "yes"),
            ("vo", if args.gl { "libmpv" } else { "gpu" }),
        ] {
            m.set_option(k, v)?;
        }
        if !args.gl {
            m.set_option("wid", win.hwnd.get() as i64)?;
        }
        Ok(())
    })?);
    if args.gl {
        render::start(cc, mpv.clone())?;
    }
    let (toggle, rx) = mpsc::channel();
    let (tx, status) = mpsc::channel();
    let ctx = cc.egui_ctx.clone();
    let worker = std::thread::Builder::new()
        .name("reproductor".into())
        .spawn(move || {
            let report = |msg: String| {
                if args.benchmark {
                    println!("{msg}");
                }
                let _ = tx.send(msg);
                ctx.request_repaint();
            };
            if let Err(e) = mpv.command("loadfile", &[&args.file, "replace"]) {
                report(format!("No se pudo abrir el video {e}"));
                return;
            }
            let mut first = true;
            loop {
                match rx.try_recv() {
                    Ok(true) => {
                        if mpv.command("cycle", &["pause"]).is_ok()
                            && let Ok(paused) = mpv.get_property::<String>("pause")
                        {
                            report(
                                if paused == "yes" {
                                    "En pausa"
                                } else {
                                    "Reproduciendo"
                                }
                                .into(),
                            );
                        }
                    }
                    Ok(false) | Err(mpsc::TryRecvError::Disconnected) => break,
                    _ => {}
                }
                match mpv.wait_event(0.05) {
                    Some(Ok(Event::PlaybackRestart)) if first => {
                        first = false;
                        let ms = start.elapsed().as_millis();
                        let get = |key| {
                            mpv.get_property::<String>(key)
                                .unwrap_or_else(|_| "n/d".into())
                        };
                        report(format!(
                            "PlaybackRestart {ms} ms | {} | {} | {}x{}",
                            get("hwdec-current"),
                            get("current-vo"),
                            get("width"),
                            get("height")
                        ));
                    }
                    Some(Ok(Event::EndFile(reason)))
                        if reason == libmpv2::mpv_end_file_reason::Error =>
                    {
                        report("No se pudo reproducir el video".into())
                    }
                    Some(Ok(Event::Shutdown)) => break,
                    Some(Err(e)) => report(format!("No se pudo reproducir el archivo ({e})")),
                    _ => {}
                }
            }
        })?;
    Ok(Demo {
        gl: args.gl,
        toggle,
        worker: Some(worker),
        status,
        text: "Abriendo…".into(),
    })
}
impl eframe::App for Demo {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        for msg in self.status.try_iter() {
            self.text = msg;
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Title(format!(
                    "Visor · {}",
                    self.text
                )));
        }
        if self.gl {
            render::paint(ui);
        }
        let rect = egui::Rect::from_center_size(ui.max_rect().center(), egui::vec2(184., 48.));
        let button =
            egui::Button::new(egui::RichText::new("Pausa / Reanudar").color(egui::Color32::WHITE))
                .fill(egui::Color32::from_rgb(107, 50, 196));
        if ui.put(rect, button).clicked() || ui.input(|i| i.key_pressed(egui::Key::Space)) {
            let _ = self.toggle.send(true);
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        let _ = self.toggle.send(false);
        render::stop();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn run() -> Result<()> {
    let start = Instant::now();
    let args = args::parse(
        std::env::args_os()
            .skip(1)
            .map(|s| s.into_string().ok().context("Ruta Unicode inválida"))
            .collect::<Result<Vec<_>>>()?,
    )?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([800., 450.]),
        ..Default::default()
    };
    eframe::run_native(
        "Visor",
        options,
        Box::new(move |cc| Ok(Box::new(init(cc, args, start)?))),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}
fn main() {
    if let Err(e) = run() {
        if std::env::args_os().any(|a| a == "--benchmark") {
            eprintln!("{e:#}");
        } else {
            unsafe {
                let _ = MessageBoxW(
                    None,
                    &HSTRING::from(format!("{e:#}")),
                    w!("Visor"),
                    MB_ICONERROR,
                );
            }
        }
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mp4_corrupto_devuelve_error() -> Result<()> {
        let path =
            std::env::temp_dir().join(format!("visor-archivo dañado-{}.mp4", std::process::id()));
        let mut file = std::fs::File::create_new(&path)?;
        struct Temp(std::path::PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let temp = Temp(path);
        std::io::Write::write_all(&mut file, b"\x00\x00\x00\x18ftypmp42")?;
        drop(file);
        let mpv = Mpv::with_initializer(|m| {
            m.set_option("config", "no")?;
            m.set_option("vo", "null")?;
            m.set_option("ao", "null")
        })?;
        mpv.command(
            "loadfile",
            &[temp.0.to_str().context("Ruta temporal inválida")?],
        )?;
        let start = Instant::now();
        while start.elapsed().as_secs() < 5 {
            if let Some(Err(libmpv2::Error::Raw(code))) = mpv.wait_event(0.1) {
                assert_eq!(code, libmpv2::mpv_error::UnknownFormat);
                return Ok(());
            }
        }
        bail!("Falta el evento de error")
    }
}
