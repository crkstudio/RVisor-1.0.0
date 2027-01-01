use super::*;
use anyhow::ensure;
use image::{DynamicImage, ImageFormat, codecs::jpeg::JpegEncoder};
use std::{
    io::{BufWriter, Write},
    path::Path,
};
pub const FORMATS: &[&str] = &[
    "PNG",
    "JPG",
    "WebP",
    "BMP",
    "TIFF",
    "GIF",
    #[cfg(feature = "avif")]
    "AVIF",
    "ICO",
    "TGA",
    "QOI",
    "FF",
    "EXR",
    "HDR",
    "PAM",
    "PPM",
    "PGM",
    "PBM",
];
#[derive(Default)]
pub struct Converter {
    pub sources: Vec<PathBuf>,
    pub format: usize,
    pub quality: usize,
    pub scale: usize,
    pub busy: bool,
    pub status: String,
    pub last: Option<PathBuf>,
}
pub enum Outcome {
    Picked(Vec<PathBuf>),
    Batch(usize, usize),
    Saved(PathBuf),
    Canceled,
    Failed(String),
}
pub fn choose(bus: Bus) {
    thread::spawn(move || {
        let file = rfd::FileDialog::new()
            .set_title("Elegí una o varias imágenes")
            .add_filter("Imágenes", args::IMAGES)
            .pick_files();
        bus.send(Event::Conversion(
            file.map_or(Outcome::Canceled, Outcome::Picked),
        ));
    });
}
pub const QUALITY: [u8; 3] = [92, 80, 100];
pub const SCALE: [u32; 3] = [100, 50, 25];
impl Converter {
    pub fn save(&mut self, sources: Vec<PathBuf>, bus: Bus) {
        self.busy = true;
        self.status = "Elegí dónde guardar…".into();
        self.last = None;
        let label = FORMATS[self.format];
        let quality = QUALITY[self.quality];
        let scale = SCALE[self.scale];
        thread::spawn(move || {
            let result =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<Outcome> {
                    let ext = label.to_ascii_lowercase();
                    if let [source] = sources.as_slice() {
                        let Some(path) = rfd::FileDialog::new()
                            .set_title("Guardar una copia nueva")
                            .add_filter(label, &[&ext])
                            .set_file_name(copy_name(source, &ext, 1))
                            .save_file()
                        else {
                            return Ok(Outcome::Canceled);
                        };
                        ensure!(args::extension(&path) == ext, "Usá la extensión .{ext}");
                        bus.send(Event::ConversionProgress(1, 1));
                        export(source, &path, quality, scale)?;
                        Ok(Outcome::Saved(path))
                    } else {
                        let Some(dir) = rfd::FileDialog::new()
                            .set_title("Guardar las copias en…")
                            .pick_folder()
                        else {
                            return Ok(Outcome::Canceled);
                        };
                        Ok(batch(&sources, &dir, &ext, quality, scale, |i| {
                            bus.send(Event::ConversionProgress(i, sources.len()))
                        }))
                    }
                }));
            let outcome = match result {
                Ok(Ok(o)) => o,
                Ok(Err(e)) => Outcome::Failed(e.to_string()),
                Err(_) => Outcome::Failed("Error al convertir la imagen".into()),
            };
            bus.send(Event::Conversion(outcome));
        });
    }
    pub fn finish(&mut self, o: Outcome) {
        self.busy = false;
        self.status = match o {
            Outcome::Picked(p) => {
                self.sources = p;
                self.last = None;
                String::new()
            }
            Outcome::Batch(saved, total) => format!(
                "Copias guardadas {saved} de {total} · Fallidas {}",
                total - saved
            ),
            Outcome::Canceled => "Operación cancelada".into(),
            Outcome::Failed(e) => e,
            Outcome::Saved(p) => {
                self.last = Some(p);
                "Copia guardada".into()
            }
        };
    }
}
fn copy_name(source: &Path, ext: &str, n: usize) -> String {
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    if n == 1 {
        format!("{stem} - copia.{ext}")
    } else {
        format!("{stem} - copia ({n}).{ext}")
    }
}
fn batch(
    sources: &[PathBuf],
    dir: &Path,
    ext: &str,
    quality: u8,
    scale: u32,
    progress: impl Fn(usize),
) -> Outcome {
    let mut saved = 0;
    let mut last = Instant::now();
    for (i, source) in sources.iter().enumerate() {
        if i == 0 || i + 1 == sources.len() || last.elapsed().as_millis() >= 100 {
            progress(i + 1);
            last = Instant::now();
        }
        let mut n = 1;
        let mut path = dir.join(copy_name(source, ext, n));
        while path.exists() {
            n += 1;
            path = dir.join(copy_name(source, ext, n));
        }
        if matches!(
            std::panic::catch_unwind(|| export(source, &path, quality, scale)),
            Ok(Ok(()))
        ) {
            saved += 1;
        }
    }
    Outcome::Batch(saved, sources.len())
}
fn export(source: &Path, path: &Path, quality: u8, scale: u32) -> Result<()> {
    let format = ImageFormat::from_path(path)?;
    let ext = args::extension(path);
    // Dos cuadros bastan para rechazar una animación en un formato estático.
    let limit = if format == ImageFormat::Gif { usize::MAX } else { 2 };
    let photo = photo::load(source, [65536; 2], limit, |_| true)?;
    ensure!(!photo.meta.preview, "No se pudo revelar el RAW completo");
    ensure!(!photo.frames.is_empty(), "Sin imagen");
    ensure!(
        photo.frames.len() == 1 || format == ImageFormat::Gif,
        "Elegí GIF para conservar la animación"
    );
    drop(photo.meta);
    let parent = path.parent().context("Carpeta inválida")?;
    let temp =
        tempfile::NamedTempFile::new_in(parent).context("No se puede escribir en esta carpeta")?;
    let mut writer = BufWriter::new(temp.as_file());
    if format == ImageFormat::Gif {
        use image::codecs::gif::{GifEncoder, Repeat};
        let mut encoder = GifEncoder::new(&mut writer);
        if photo.frames.len() > 1 {
            encoder.set_repeat(Repeat::Infinite)?;
        }
        for (frame, delay) in photo.frames {
            let rgba = prepare(frame, scale, false).into_rgba8();
            encoder.encode_frame(image::Frame::from_parts(
                rgba,
                0,
                0,
                image::Delay::from_saturating_duration(delay),
            ))?;
        }
    } else if scale == 100
        && matches!(ext.as_str(), "png" | "webp" | "bmp" | "tiff" | "qoi" | "tga" | "pam")
    {
        let (frame, _) = photo.frames.into_iter().next().context("Sin imagen")?;
        let mut frame = std::sync::Arc::unwrap_or_clone(frame);
        let [w, h] = frame.resolution();
        // Despremultiplicar sobre el mismo búfer que consume el codificador.
        for pixel in frame.pixels_mut() {
            if pixel.a() != 255 {
                let rgba = pixel.to_srgba_unmultiplied();
                *bytemuck::cast_mut::<_, [u8; 4]>(pixel) = rgba;
            }
        }
        image::write_buffer_with_format(
            &mut writer,
            bytemuck::cast_slice(frame.pixels()),
            w as u32,
            h as u32,
            image::ColorType::Rgba8,
            format,
        )?;
    } else {
        let (frame, _) = photo.frames.into_iter().next().context("Sin imagen")?;
        let white = matches!(ext.as_str(), "jpg" | "hdr" | "pbm" | "ppm" | "pgm");
        let mut image = prepare(frame, scale, white);
        if format == ImageFormat::Ico && (image.width() > 256 || image.height() > 256) {
            image = image.thumbnail(256, 256);
        }
        use image::codecs::pnm::{PnmEncoder, PnmSubtype, SampleEncoding::Binary};
        match ext.as_str() {
            "jpg" => JpegEncoder::new_with_quality(&mut writer, quality).encode_image(&image)?,
            "ff" => image.into_rgba16().write_to(&mut writer, format)?,
            "exr" => image.into_rgba32f().write_to(&mut writer, format)?,
            "hdr" => image.into_rgb32f().write_to(&mut writer, format)?,
            "ppm" => image.write_with_encoder(
                PnmEncoder::new(&mut writer).with_subtype(PnmSubtype::Pixmap(Binary)),
            )?,
            "pgm" | "pbm" => {
                let mut gray = image.into_luma8();
                let subtype = if ext == "pbm" {
                    for value in gray.as_mut() {
                        *value = u8::from(*value >= 128);
                    }
                    PnmSubtype::Bitmap(Binary)
                } else {
                    PnmSubtype::Graymap(Binary)
                };
                gray.write_with_encoder(PnmEncoder::new(&mut writer).with_subtype(subtype))?;
            }
            _ => image.write_to(&mut writer, format)?,
        }
    }
    writer.flush()?;
    drop(writer);
    // Publicar sólo una copia terminada, sin reemplazar archivos ni enlaces.
    temp.persist_noclobber(path)
        .context("Elegí un nombre nuevo en una carpeta con permiso de escritura")?;
    Ok(())
}
fn prepare(frame: std::sync::Arc<egui::ColorImage>, scale: u32, white: bool) -> DynamicImage {
    let [w, h] = frame.resolution().map(|n| n as u32);
    let mut image = if white {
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
    image
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copias_sin_reemplazo() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let d = dir.path();
        let src = d.join("a ñ.png");
        image::RgbaImage::from_pixel(80, 40, image::Rgba([28u8, 50, 129, 0])).save(&src)?;
        let data = std::fs::read(&src)?;
        for ext in FORMATS {
            let target = d.join(format!("b.{ext}"));
            export(&src, &target, 92, 50).with_context(|| format!("Escribir {ext}"))?;
            let result =
                photo::load(&target, [100; 2], usize::MAX, |_| true).with_context(|| format!("Abrir {ext}"))?;
            assert_eq!(result.meta.size, [40, 20], "{ext}");
            if matches!(*ext, "JPG" | "PBM" | "PGM" | "PPM") {
                assert_eq!(result.frames[0].0.pixels()[0].to_array(), [255; 4], "{ext}");
            }
            assert!(export(&src, &target, 92, 100).is_err());
        }
        assert!(export(&src, &src, 92, 100).is_err());
        assert_eq!(std::fs::read(&src)?, data);
        Ok(())
    }
    #[test]
    fn conserva_animacion() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let src = dir.path().join("origen.gif");
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(std::fs::File::create_new(&src)?);
            for value in [0, 255] {
                let im = image::RgbaImage::from_pixel(12, 8, image::Rgba([value, 0, 0, 255]));
                encoder.encode_frame(image::Frame::from_parts(
                    im,
                    0,
                    0,
                    image::Delay::from_numer_denom_ms(90, 1),
                ))?;
            }
        }
        let target = dir.path().join("copia.gif");
        export(&src, &target, 92, 50)?;
        let decoded = photo::load(&target, [100; 2], usize::MAX, |_| true)?;
        assert_eq!(photo::load(&target, [100; 2], 1, |_| false)?.frames.len(), 1);
        assert_eq!(decoded.meta.size, [6, 4]);
        assert_eq!(decoded.frames.len(), 2);
        assert_eq!(decoded.frames[1].1.as_millis(), 90);
        assert!(export(&src, &target.with_extension("jpg"), 92, 50).is_err());
        Ok(())
    }
    #[test]
    fn lote_con_errores_y_nombres_repetidos() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let d = dir.path();
        let source = d.join("a.svg");
        std::fs::write(&source, include_bytes!("../marca/visor.svg"))?;
        let existing = d.join("a - copia.png");
        std::fs::write(&existing, b"original")?;
        let files = [source.clone(), d.join("error.png"), source];
        assert!(matches!(
            batch(&files, d, "png", 92, 100, |_| {}),
            Outcome::Batch(2, 3)
        ));
        assert_eq!(std::fs::read(existing)?, b"original");
        for n in 2..=3 {
            image::open(d.join(format!("a - copia ({n}).png")))?;
        }
        Ok(())
    }
}
