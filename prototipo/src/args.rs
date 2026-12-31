use anyhow::{Context, Result, ensure};
use std::path::Path;

#[derive(Debug)]
pub struct Args {
    pub gl: bool,
    pub benchmark: bool,
    pub file: String,
}
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Args> {
    let mut gl = true;
    let mut benchmark = false;
    let mut file = None;
    for arg in args {
        match arg.as_str() {
            "--gl" => gl = true,
            "--wid" => gl = false,
            "--benchmark" => benchmark = true,
            _ => {
                ensure!(
                    file.is_none() && !arg.starts_with('-') && !arg.contains("://"),
                    "Se requiere un único video local"
                );
                let ext = Path::new(&arg)
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default();
                ensure!(
                    ["mp4", "mkv", "mov", "avi", "webm"]
                        .iter()
                        .any(|e| ext.eq_ignore_ascii_case(e)),
                    "Formato no admitido"
                );
                file = Some(arg);
            }
        }
    }
    Ok(Args {
        gl,
        benchmark,
        file: file.context("Uso: visor.exe [--gl | --wid] [--benchmark] archivo.mp4")?,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_y_red() -> Result<()> {
        let path = r"\\equipo\carpeta\año 1.MP4";
        let a = parse(["--benchmark", "--wid", path].map(String::from))?;
        assert!(!a.gl && a.benchmark && a.file == path);
        Ok(())
    }
    #[test]
    fn rechaza_entradas_invalidas() {
        for a in [
            vec![],
            vec!["https://ejemplo/x.mp4"],
            vec!["a.exe"],
            vec!["a.mp4", "b.mov"],
            vec!["--otro"],
        ] {
            assert!(parse(a.into_iter().map(String::from)).is_err());
        }
    }
}
