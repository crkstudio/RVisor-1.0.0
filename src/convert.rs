use super::*;
use anyhow::ensure;
use image::{DynamicImage, ImageFormat, codecs::jpeg::JpegEncoder};
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};
pub const FORMATS: [(&str, ImageFormat); 5] = [
    ("PNG", ImageFormat::Png),
    ("JPG", ImageFormat::Jpeg),
    ("WebP", ImageFormat::WebP),
    ("BMP", ImageFormat::Bmp),
    ("TIFF", ImageFormat::Tiff),
];
#[derive(Default)]
pub struct Converter {
    pub source: Option<PathBuf>,
    pub format: usize,
    pub quality: usize,
    pub scale: usize,
    pub busy: bool,
    pub status: String,
    pub last: Option<PathBuf>,
}
pub enum Outcome {
    Picked(PathBuf),
    Saved(PathBuf),
    Canceled,
    Failed(String),
}
pub fn choose(bus: Bus) {
    thread::spawn(move || {
        let file = rfd::FileDialog::new()
            .set_title("Elegí una foto")
            .add_filter("Imágenes", &args::TYPES[..args::TYPES.len() - 5])
            .pick_file();
        bus.send(Event::Conversion(
            file.map_or(Outcome::Canceled, Outcome::Picked),
        ));
    });
}
pub const QUALITY: [u8; 3] = [92, 80, 100];
pub const SCALE: [u32; 3] = [100, 50, 25];
impl Converter {
    pub fn save(&mut self, source: PathBuf, bus: Bus) {
        self.busy = true;
        self.status = "Elegí dónde guardar la copia…".into();
        self.last = None;
        let (label, format) = FORMATS[self.format];
        let quality = QUALITY[self.quality];
        let scale = SCALE[self.scale];
        thread::spawn(move || {
            let result =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<Outcome> {
                    let ext = label.to_ascii_lowercase();
                    let mut name = source.file_stem().unwrap_or_default().to_owned();
                    name.push(format!(" - copia.{ext}"));
                    let Some(path) = rfd::FileDialog::new()
                        .set_title("Guardar una copia nueva")
                        .add_filter(label, &[&ext])
                        .set_file_name(name.to_string_lossy())
                        .save_file()
                    else {
                        return Ok(Outcome::Canceled);
                    };
                    ensure!(args::extension(&path) == ext, "Usá la extensión .{ext}");
                    bus.send(Event::ConversionProgress);
                    export(&source, &path, format, quality, scale)?;
                    Ok(Outcome::Saved(path))
                }));
            let outcome = match result {
                Ok(Ok(o)) => o,
                Ok(Err(e)) => Outcome::Failed(e.to_string()),
                Err(_) => Outcome::Failed("Error al convertir la foto".into()),
            };
            bus.send(Event::Conversion(outcome));
        });
    }
    pub fn finish(&mut self, o: Outcome) {
        self.busy = false;
        self.status = match o {
            Outcome::Picked(p) => {
                self.source = Some(p);
                self.last = None;
                String::new()
            }
            Outcome::Canceled => "Operación cancelada".into(),
            Outcome::Failed(e) => e,
            Outcome::Saved(p) => {
                self.last = Some(p);
                "Copia guardada".into()
            }
        };
    }
}
fn export(source: &Path, path: &Path, format: ImageFormat, quality: u8, scale: u32) -> Result<()> {
    let photo = photo::load(source, [65536; 2], |_| true)?;
    ensure!(!photo.meta.preview, "No se pudo revelar el RAW completo");
    ensure!(photo.frames.len() == 1, "No se convierten animaciones");
    let (frame, _) = photo.frames.into_iter().next().context("Sin imagen")?;
    let [w, h] = frame.resolution().map(|n| n as u32);
    let mut image = if format == ImageFormat::Jpeg {
        let rgb = image::RgbImage::from_fn(w, h, |x, y| {
            let c = frame.pixels()[(y * w + x) as usize];
            let a = 255 - c.a();
            image::Rgb([
                c.r().saturating_add(a),
                c.g().saturating_add(a),
                c.b().saturating_add(a),
            ])
        });
        DynamicImage::ImageRgb8(rgb)
    } else {
        DynamicImage::ImageRgba8(image::RgbaImage::from_fn(w, h, |x, y| {
            image::Rgba(frame.pixels()[(y * w + x) as usize].to_srgba_unmultiplied())
        }))
    };
    drop(frame);
    if scale < 100 {
        image = image.thumbnail((w * scale / 100).max(1), (h * scale / 100).max(1));
    }
    // Publicar solo una copia terminada. El movimiento sin reemplazo también protege alias y enlaces.
    let parent = path.parent().context("Carpeta inválida")?;
    let temp = parent.join(format!(
        ".visor-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    let file = File::create_new(&temp).context("No se puede escribir en esta carpeta")?;
    let _guard = Temporary(temp.clone());
    let mut writer = BufWriter::new(file);
    if format == ImageFormat::Jpeg {
        JpegEncoder::new_with_quality(&mut writer, quality).encode_image(&image)?;
    } else {
        image.write_to(&mut writer, format)?;
    }
    writer.flush()?;
    drop(writer);
    use std::os::windows::ffi::OsStrExt;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let src = wide(&temp);
    let dst = wide(path);
    unsafe {
        ensure!(
            windows_sys::Win32::Storage::FileSystem::MoveFileW(src.as_ptr(), dst.as_ptr()) != 0,
            "Elegí un nombre nuevo en una carpeta con permiso de escritura"
        );
    }
    Ok(())
}
struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copias_sin_reemplazo() -> Result<()> {
        let d = std::env::temp_dir().join(format!("visor-fotos-{}", std::process::id()));
        std::fs::create_dir(&d)?;
        let src = d.join("a ñ.png");
        image::RgbaImage::from_pixel(80, 40, image::Rgba([28u8, 50, 129, 0])).save(&src)?;
        let data = std::fs::read(&src)?;
        for (ext, f) in FORMATS {
            let target = d.join(format!("b.{ext}"));
            export(&src, &target, f, 92, 50)?;
            let result = image::open(&target)?;
            assert_eq!([result.width(), result.height()], [40, 20]);
            if f == ImageFormat::Jpeg {
                assert_eq!(result.to_rgb8().get_pixel(0, 0).0, [255; 3]);
            }
            assert!(export(&src, &target, f, 92, 100).is_err());
            std::fs::remove_file(target)?;
        }
        assert!(export(&src, &src, ImageFormat::Png, 92, 100).is_err());
        assert_eq!(std::fs::read(&src)?, data);
        std::fs::remove_file(src)?;
        std::fs::remove_dir(d)?;
        Ok(())
    }
}
