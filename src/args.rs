use anyhow::{Result, ensure};
use std::path::{Path, PathBuf};
use windows_sys::Win32::UI::Shell::StrCmpLogicalW;

pub const IMAGES: &[&str] = &[
    #[cfg(feature = "jxl")]
    "jxl",
    #[cfg(feature = "avif")]
    "avif",
    #[cfg(feature = "raw")]
    "dng",
    #[cfg(feature = "raw")]
    "arw",
    #[cfg(feature = "raw")]
    "nef",
    #[cfg(feature = "raw")]
    "nrw",
    #[cfg(feature = "raw")]
    "cr2",
    #[cfg(feature = "raw")]
    "cr3",
    #[cfg(feature = "raw")]
    "crw",
    #[cfg(feature = "raw")]
    "raf",
    #[cfg(feature = "raw")]
    "rw2",
    #[cfg(feature = "raw")]
    "orf",
    #[cfg(feature = "raw")]
    "pef",
    #[cfg(feature = "raw")]
    "srw",
    #[cfg(feature = "raw")]
    "rwl",
    #[cfg(feature = "raw")]
    "raw",
    "jpg",
    "jpeg",
    "png",
    "gif",
    "webp",
    "bmp",
    "tif",
    "tiff",
    "svg",
    "ico",
    "tga",
    "qoi",
    "ff",
    "hdr",
    "exr",
    "dds",
    "pnm",
    "pam",
    "ppm",
    "pgm",
    "pbm",
    "jfif",
    "jpe",
];
pub const VIDEOS: &[&str] = &["mp4", "mkv", "webm", "mov", "avi"];
pub fn video(p: &Path) -> bool {
    p.extension().and_then(|x| x.to_str())
        .is_some_and(|ext| VIDEOS.iter().any(|v| ext.eq_ignore_ascii_case(v)))
}
pub fn extension(p: &Path) -> String {
    p.extension()
        .and_then(|x| x.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}
pub fn validate(p: &Path) -> Result<()> {
    let ext = extension(p);
    let s = p
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("Ruta Unicode inválida"))?;
    let clean = s.replace('/', "\\");
    let plain = clean.strip_prefix(r"\\?\").unwrap_or(&clean);
    let unc = plain
        .strip_prefix(r"\\")
        .or_else(|| plain.strip_prefix(r"UNC\"));
    let drive = plain.as_bytes().get(1) == Some(&b':') && plain.as_bytes()[0].is_ascii_alphabetic();
    ensure!(
        p.is_absolute()
            && (drive
                || unc.is_some_and(|v| v.split('\\').count() >= 3
                    && !v.starts_with(".\\")
                    && !v.starts_with("?\\")))
            && !plain.chars().any(char::is_control)
            && !plain.contains(['*', '?', '"', '<', '>', '|'])
            && !plain[if drive { 2 } else { 0 }..].contains(':')
            && s.encode_utf16().count() <= 32766
            && (IMAGES.contains(&ext.as_str()) || VIDEOS.contains(&ext.as_str())),
        "Ruta o formato no admitido"
    );
    Ok(())
}
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<(bool, Option<PathBuf>)> {
    let mut bench = false;
    let mut file = None;
    for a in args {
        if a == "--benchmark" {
            bench = true;
            continue;
        }
        ensure!(
            file.is_none() && !a.starts_with('-') && !a.contains("://"),
            "Indicá un solo archivo"
        );
        let p = std::path::absolute(a)?;
        validate(&p)?;
        file = Some(p);
    }
    Ok((bench, file))
}
fn sort_key(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.file_name().unwrap_or_default().encode_wide().chain([0]).collect()
}
pub fn scan(path: &Path) -> Result<(Vec<PathBuf>, Option<usize>)> {
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(path.parent().unwrap_or(path))?.flatten() {
        if !entry.file_type().is_ok_and(|f| f.is_file()) {
            continue;
        }
        let p = entry.path();
        if validate(&p).is_ok() {
            paths.push((sort_key(&p), p));
        }
    }
    // StrCmpLogicalW recibe nombres terminados en cero, preparados una vez por archivo.
    paths.sort_by(|(a, _), (b, _)| unsafe {
        StrCmpLogicalW(a.as_ptr(), b.as_ptr()).cmp(&0)
    });
    let files: Vec<_> = paths.into_iter().map(|(_, p)| p).collect();
    let index = files.iter().position(|p| p == path);
    Ok((files, index))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orden() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let paths = ["Ñ2.jpg", "Ñ10.jpg"].map(|name| dir.path().join(name));
        for p in &paths {
            std::fs::File::create(p)?;
        }
        let (files, index) = scan(&paths[1])?;
        assert_eq!(files, paths);
        assert_eq!(index, Some(1));
        Ok(())
    }
    #[test]
    fn argumentos() -> Result<()> {
        assert!(parse([])?.1.is_none());
        assert!(parse(["--benchmark", r"\\equipo\Fotos\año 2.JPG"].map(String::from))?.0);
        for s in [
            "https://sitio/a.jpg",
            "--otro",
            "x.exe",
            r"\\.\pipe\ejemplo.jpg",
            r"C:\abc:datos.jpg",
        ] {
            assert!(parse([s.into()]).is_err(), "{s}");
        }
        Ok(())
    }
}
