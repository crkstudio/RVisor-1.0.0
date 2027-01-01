use anyhow::{Context, Result, ensure};
use eframe::egui::ColorImage;
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageReader, metadata::Orientation};
use std::{
    io::{BufRead, BufReader, Cursor, Read},
    path::Path,
    sync::Arc,
    time::{Duration, SystemTime},
};
pub type Photo = Vec<(Arc<ColorImage>, Duration)>;
const MIB: usize = 1024 * 1024;
fn check(w: u32, h: u32) -> Result<()> {
    ensure!(
        w > 0 && h > 0 && w <= 65536 && h <= 65536 && u64::from(w) * u64::from(h) <= 64_000_000,
        "Dimensiones fuera del límite"
    );
    Ok(())
}
// Promedio por áreas enteras para RGB8. Una fila de acumuladores evita
// reservar una segunda imagen intermedia y permite leer el original en orden.
fn reduce_rgb(im: &image::RgbImage, max: [u32; 2], orientation: Orientation) -> ColorImage {
    use Orientation::*;
    let transpose = swaps_axes(orientation);
    let flip_x = matches!(orientation, FlipHorizontal | Rotate180 | Rotate270 | Rotate270FlipH);
    let flip_y = matches!(orientation, FlipVertical | Rotate180 | Rotate90 | Rotate270FlipH);
    let (w, h) = (im.width() as usize, im.height() as usize);
    let scale = (max[0] as f64 / w as f64).min(max[1] as f64 / h as f64);
    let width = ((w as f64 * scale).round() as usize).max(1);
    let height = ((h as f64 * scale).round() as usize).max(1);
    let size = if transpose { [height, width] } else { [width, height] };
    let mut output = Vec::with_capacity(width * height);
    if orientation != NoTransforms {
        output.resize(width * height, eframe::egui::Color32::BLACK);
    }
    let mut sums = vec![0u32; w * 3];
    // En un eje invertido, los empates se redondean hacia el borde contrario.
    let bias_x = (width - usize::from(flip_x)) / 2;
    let bias_y = (height - usize::from(flip_y)) / 2;
    let ends: Vec<_> = (1..=width).map(|x| (x * w + bias_x) / width).collect();
    let mut top = 0;
    for y in 1..=height {
        let bottom = (y * h + bias_y) / height;
        sums.fill(0);
        for row in im.as_raw()[top * w * 3..bottom * w * 3].chunks_exact(w * 3) {
            for (acc, &v) in sums.iter_mut().zip(row) {
                *acc += u32::from(v);
            }
        }
        let mut left = 0;
        for (x, &right) in ends.iter().enumerate() {
            let n = ((right - left) * (bottom - top)) as u64;
            let mut rgb = [n / 2; 3];
            for px in sums[left * 3..right * 3].as_chunks::<3>().0 {
                for c in 0..3 {
                    rgb[c] += u64::from(px[c]);
                }
            }
            let [r, g, b] = rgb.map(|v| (v / n) as u8);
            let pixel = eframe::egui::Color32::from_rgb(r, g, b);
            if orientation == NoTransforms {
                output.push(pixel);
            } else {
                let col = if flip_x { width - 1 - x } else { x };
                let row = if flip_y { height - y } else { y - 1 };
                let i = if transpose { col * height + row } else { row * width + col };
                output[i] = pixel;
            }
            left = right;
        }
        top = bottom;
    }
    ColorImage::new(size, output)
}
fn pixels(mut im: DynamicImage, max: [u32; 2], orientation: Orientation) -> Arc<ColorImage> {
    if let Some(rgb) = im.as_rgb8() {
        let mut bounds = max;
        if swaps_axes(orientation) {
            bounds.swap(0, 1);
        }
        if im.width() > bounds[0] || im.height() > bounds[1] {
            return Arc::new(reduce_rgb(rgb, bounds, orientation));
        }
    }
    im.apply_orientation(orientation);
    if im.width() > max[0] || im.height() > max[1] {
        im = im.thumbnail(max[0], max[1]);
    }
    let size = [im.width() as usize, im.height() as usize];
    Arc::new(if let Some(rgb) = im.as_rgb8() {
        ColorImage::from_rgb(size, rgb)
    } else {
        ColorImage::from_rgba_unmultiplied(size, &im.into_rgba8())
    })
}
fn animation<'a>(
    mut decoder: impl ImageDecoder + AnimationDecoder<'a> + 'a,
    max: [u32; 2],
    limit: usize,
) -> Result<Decoded> {
    decoder.set_limits(limits())?;
    let (w, h) = decoder.dimensions();
    check(w, h)?;
    ensure!(decoder.total_bytes() <= 320 * MIB as u64, "Imagen demasiado grande");
    let mut out = vec![];
    let mut bytes = 0usize;
    for f in decoder.into_frames().take(limit) {
        let f = f?;
        let delay = Duration::from(f.delay()).max(Duration::from_millis(10));
        let im = f.into_buffer();
        check(im.width(), im.height())?;
        bytes += im.len();
        ensure!(
            bytes <= 256 * MIB && out.len() < 4096,
            "Animación demasiado grande"
        );
        out.push((pixels(im.into(), max, Orientation::NoTransforms), delay));
    }
    ensure!(!out.is_empty(), "Sin cuadros");
    Ok(Decoded {
        frames: out,
        meta: Meta { size: [w, h], ..Default::default() },
    })
}

#[derive(Clone, Default)]
pub struct Meta {
    pub vector: Option<Arc<resvg::usvg::Tree>>,
    pub preview: bool,
    pub size: [u32; 2],
    pub camera: String,
    pub format: &'static str,
}
#[derive(Clone, Default)]
pub struct Decoded {
    pub frames: Photo,
    pub meta: Meta,
}
fn swaps_axes(orientation: Orientation) -> bool {
    use Orientation::*;
    matches!(orientation, Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH)
}
impl Decoded {
    fn single(im: DynamicImage, max: [u32; 2], orientation: Orientation) -> Result<Self> {
        check(im.width(), im.height())?;
        let mut size = [im.width(), im.height()];
        if swaps_axes(orientation) {
            size.swap(0, 1);
        }
        Ok(Self {
            frames: vec![(pixels(im, max, orientation), Duration::ZERO)],
            meta: Meta {
                size,
                ..Default::default()
            },
        })
    }
}
trait Decoder: Sync {
    fn name(&self) -> &'static str;
    fn accepts(&self, data: &[u8]) -> bool;
    fn decode(&self, data: &[u8], max: [u32; 2], orientation: Orientation) -> Result<Decoded>;
}
fn limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(65536);
    limits.max_image_height = Some(65536);
    limits.max_alloc = Some(384 * MIB as u64);
    limits
}
fn metadata(data: &[u8]) -> (Orientation, String) {
    let Ok(ex) = exif::Reader::new().read_from_container(&mut Cursor::new(data)) else {
        return (Orientation::NoTransforms, String::new());
    };
    let field = |tag| ex.get_field(tag, exif::In::PRIMARY);
    let orient = field(exif::Tag::Orientation)
        .and_then(|f| f.value.get_uint(0))
        .and_then(|x| Orientation::from_exif(x as u8))
        .unwrap_or(Orientation::NoTransforms);
    let info = [exif::Tag::Model, exif::Tag::DateTimeOriginal]
        .into_iter()
        .filter_map(field)
        .map(|f| {
            f.display_value()
                .to_string()
                .trim_matches('"')
                .chars()
                .take(64)
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(" · ");
    (orient, info)
}
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
fn raster(data: Vec<u8>, dims: (usize, usize), color: Option<ColorSpace>) -> Result<DynamicImage> {
    let (w, h) = (dims.0 as u32, dims.1 as u32);
    check(w, h)?;
    let img = match color {
        Some(ColorSpace::RGB) => image::RgbImage::from_raw(w, h, data).map(DynamicImage::ImageRgb8),
        Some(ColorSpace::RGBA) => {
            image::RgbaImage::from_raw(w, h, data).map(DynamicImage::ImageRgba8)
        }
        Some(ColorSpace::Luma) => {
            image::GrayImage::from_raw(w, h, data).map(DynamicImage::ImageLuma8)
        }
        Some(ColorSpace::LumaA) => {
            image::GrayAlphaImage::from_raw(w, h, data).map(DynamicImage::ImageLumaA8)
        }
        _ => None,
    };
    img.context("Píxeles inválidos")
}
struct Jpeg;
impl Decoder for Jpeg {
    fn name(&self) -> &'static str {
        "JPEG"
    }
    fn accepts(&self, d: &[u8]) -> bool {
        d.starts_with(&[255, 216, 255])
    }
    fn decode(&self, d: &[u8], max: [u32; 2], o: Orientation) -> Result<Decoded> {
        use zune_jpeg::{JpegDecoder, JpegScale};
        let open = || {
            let options = DecoderOptions::default()
                .set_max_width(65536)
                .set_max_height(65536)
                .jpeg_set_out_colorspace(ColorSpace::RGB);
            JpegDecoder::new_with_options(ZCursor::new(d), options)
        };
        let mut r = open();
        r.decode_headers()
            .map_err(|_| anyhow::anyhow!("Cabecera JPEG inválida"))?;
        let dims = r.dimensions().context("Sin dimensiones")?;
        check(dims.0 as u32, dims.1 as u32)?;
        let mut original = [dims.0 as u32, dims.1 as u32];
        if swaps_axes(o) {
            original.swap(0, 1);
        }
        // Reconstruir sólo los bloques necesarios para cubrir la vista, sin ampliar.
        let scale = [
            JpegScale::Eighth, JpegScale::Quarter, JpegScale::ThreeEighths, JpegScale::Half,
        ].into_iter().find(|s| {
            (0..2).any(|i| original[i] as usize * s.numerator() >= max[i] as usize * s.denominator())
        });
        if let Some(scale) = scale
            && let Some(small) = r.scaled_dimensions(scale)
            && let Some(len) = r.scaled_output_buffer_size(scale)
        {
            let mut bytes = vec![0; len];
            if r.decode_scaled_into(scale, &mut bytes).is_ok() {
                let image = raster(bytes, small, r.output_colorspace())?;
                drop(r);
                let mut decoded = Decoded::single(image, max, o)?;
                decoded.meta.size = original;
                return Ok(decoded);
            }
            r = open();
        }
        let bytes = r.decode().map_err(|_| anyhow::anyhow!("JPEG dañado"))?;
        let image = raster(bytes, dims, r.output_colorspace())?;
        drop(r);
        Decoded::single(image, max, o)
    }
}
struct Png;
impl Decoder for Png {
    fn name(&self) -> &'static str {
        "PNG"
    }
    fn accepts(&self, d: &[u8]) -> bool {
        d.starts_with(b"\x89PNG\r\n\x1a\n")
    }
    fn decode(&self, d: &[u8], max: [u32; 2], o: Orientation) -> Result<Decoded> {
        let options = DecoderOptions::default()
            .set_max_width(65536)
            .set_max_height(65536)
            .png_set_strip_to_8bit(true)
            .png_set_confirm_crc(true);
        let mut r = zune_png::PngDecoder::new_with_options(ZCursor::new(d), options);
        r.decode_headers()
            .map_err(|_| anyhow::anyhow!("Cabecera PNG inválida"))?;
        let dims = r.dimensions().context("Sin dimensiones")?;
        check(dims.0 as u32, dims.1 as u32)?;
        let size = [dims.0 as u32, dims.1 as u32];
        if o == Orientation::NoTransforms
            && size[0] <= max[0] && size[1] <= max[1]
            && r.colorspace() == Some(ColorSpace::RGBA)
            && r.output_buffer_size() == Some(dims.0 * dims.1 * 4)
            && !r.is_animated()
        {
            let mut image = ColorImage::filled([dims.0, dims.1], eframe::egui::Color32::TRANSPARENT);
            r.decode_into(bytemuck::cast_slice_mut(image.pixels_mut()))
                .map_err(|_| anyhow::anyhow!("PNG dañado"))?;
            for pixel in image.pixels_mut() {
                if pixel.a() != 255 {
                    let [r, g, b, a] = pixel.to_array();
                    *pixel = eframe::egui::Color32::from_rgba_unmultiplied(r, g, b, a);
                }
            }
            return Ok(Decoded {
                frames: vec![(Arc::new(image), Duration::ZERO)],
                meta: Meta { size, ..Default::default() },
            });
        }
        let bytes = r.decode_raw().map_err(|_| anyhow::anyhow!("PNG dañado"))?;
        Decoded::single(raster(bytes, dims, r.colorspace())?, max, o)
    }
}
use image::ImageFormat as F;
#[derive(Clone, Copy, PartialEq)]
pub struct SvgView {
    pub size: [u32; 2],
    pub extent: [f32; 2],
    pub origin: [f32; 2],
}
impl SvgView {
    pub fn fit(tree: &resvg::usvg::Tree, max: [u32; 2]) -> Result<ColorImage> {
        let size = tree.size();
        let scale = (max[0] as f32 / size.width())
            .min(max[1] as f32 / size.height())
            .min(1.);
        let [w, h] = [size.width(), size.height()].map(|v| (v * scale).ceil() as u32);
        Self {
            size: [w.min(max[0]), h.min(max[1])],
            extent: [size.width() * scale, size.height() * scale],
            origin: [0.; 2],
        }
        .render(tree)
    }
    pub fn render(self, tree: &resvg::usvg::Tree) -> Result<ColorImage> {
        use resvg::tiny_skia::{PixmapMut, Transform};
        let [w, h] = self.size;
        check(w, h)?;
        let sx = self.extent[0] / tree.size().width();
        let sy = self.extent[1] / tree.size().height();
        let mut image =
            ColorImage::filled([w as usize, h as usize], eframe::egui::Color32::TRANSPARENT);
        let draw = |pixels: &mut [u8], x: u32, y: u32, width, height| -> Result<()> {
            let mut target = PixmapMut::from_bytes(pixels, width, height)
                .context("Tamaño SVG inválido")?;
            let transform = Transform::from_row(
                sx, 0., 0., sy, -self.origin[0] - x as f32, -self.origin[1] - y as f32,
            );
            resvg::render(tree, transform, &mut target);
            Ok(())
        };
        let pixels = bytemuck::cast_slice_mut(image.pixels_mut());
        // resvg permite capas de 5×5 lienzos. Solo subdividir si hay capas grandes.
        const TILE: u32 = 384;
        if (w <= TILE && h <= TILE) || !large_layer(tree.root(), sx * sy) {
            draw(pixels, 0, 0, w, h)?;
            return Ok(image);
        }
        // Mantener el margen de los filtros incluso en el último bloque de cada fila.
        let mut tile = vec![0; (TILE * TILE * 4) as usize];
        for y in (0..h).step_by(TILE as usize) {
            for x in (0..w).step_by(TILE as usize) {
                tile.fill(0);
                draw(&mut tile, x, y, TILE, TILE)?;
                let bytes = TILE.min(w - x) as usize * 4;
                let rows = TILE.min(h - y) as usize;
                for (i, row) in tile.chunks_exact(TILE as usize * 4).take(rows).enumerate() {
                    let start = ((y as usize + i) * w as usize + x as usize) * 4;
                    pixels[start..start + bytes].copy_from_slice(&row[..bytes]);
                }
            }
        }
        Ok(image)
    }
}

fn large_layer(group: &resvg::usvg::Group, scale_area: f32) -> bool {
    if group.should_isolate() {
        let bounds = group.abs_layer_bounding_box();
        let limit = if group.filters().is_empty() {
            4_000_000.
        } else {
            1_000_000.
        };
        if bounds.width() * bounds.height() * scale_area > limit {
            return true;
        }
    }
    group.children().iter().any(|node| match node {
        resvg::usvg::Node::Group(child) => large_layer(child, scale_area),
        _ => false,
    })
}

struct Svg;
impl Decoder for Svg {
    fn name(&self) -> &'static str {
        "SVG"
    }
    fn accepts(&self, data: &[u8]) -> bool {
        data.strip_prefix(b"\xef\xbb\xbf")
            .unwrap_or(data)
            .trim_ascii_start()
            .starts_with(b"<")
    }
    fn decode(&self, data: &[u8], max: [u32; 2], _: Orientation) -> Result<Decoded> {
        let xml = std::str::from_utf8(data)?;
        let mut opts = resvg::usvg::Options::default();
        if xml.contains("<text") || xml.contains(":text") {
            opts.fontdb_mut().load_system_fonts();
        }
        // Sólo se admiten imágenes incorporadas, nunca rutas del disco ni de red.
        opts.image_href_resolver.resolve_string = Box::new(|_, _| None);
        let tree = resvg::usvg::Tree::from_str(xml, &opts)?;
        let size = tree.size();
        let original = [size.width(), size.height()].map(|v| v.ceil() as u32);
        check(original[0], original[1])?;
        let image = SvgView::fit(&tree, max)?;
        Ok(Decoded {
            frames: vec![(Arc::new(image), Duration::ZERO)],
            meta: Meta {
                size: original,
                vector: Some(Arc::new(tree)),
                ..Default::default()
            },
        })
    }
}
struct Common(F);
impl Decoder for Common {
    fn name(&self) -> &'static str {
        match self.0 {
            F::Gif => "GIF",
            F::WebP => "WebP",
            F::Tiff => "TIFF",
            F::Ico => "ICO",
            F::Qoi => "QOI",
            F::Farbfeld => "Farbfeld",
            F::OpenExr => "EXR",
            F::Hdr => "HDR",
            F::Dds => "DDS",
            F::Pnm => "PNM",
            F::Tga => "TGA",
            _ => "BMP",
        }
    }
    fn accepts(&self, data: &[u8]) -> bool {
        image::guess_format(data).ok() == Some(self.0)
    }
    fn decode(&self, data: &[u8], max: [u32; 2], o: Orientation) -> Result<Decoded> {
        let mut r = ImageReader::with_format(Cursor::new(data), self.0);
        r.limits(limits());
        still(r.into_decoder()?, max, o)
    }
}
fn still(mut decoder: impl ImageDecoder, max: [u32; 2], o: Orientation) -> Result<Decoded> {
    let (w, h) = decoder.dimensions();
    check(w, h)?;
    ensure!(decoder.total_bytes() <= 320 * MIB as u64, "Imagen demasiado grande");
    let orient = if o == Orientation::NoTransforms {
        decoder.orientation().unwrap_or(o)
    } else {
        o
    };
    Decoded::single(DynamicImage::from_decoder(decoder)?, max, orient)
}
#[cfg(feature = "avif")]
mod avif;
#[cfg(feature = "jxl")]
mod jxl;
#[cfg(feature = "raw")]
mod raw;
static DECODERS: &[&dyn Decoder] = &[
    #[cfg(feature = "jxl")]
    &jxl::Jxl,
    #[cfg(feature = "avif")]
    &avif::Avif,
    &Jpeg,
    &Png,
    &Common(F::Bmp),
    #[cfg(feature = "raw")]
    &raw::Raw,
    &Common(F::Tiff),
    &Svg,
    &Common(F::Ico),
    &Common(F::Qoi),
    &Common(F::Farbfeld),
    &Common(F::OpenExr),
    &Common(F::Hdr),
    &Common(F::Dds),
    &Common(F::Pnm),
];
#[cfg(test)]
fn decode(data: &[u8], max: [u32; 2]) -> Result<Decoded> {
    decode_file(data, max, usize::MAX, false)
}
fn decode_file(data: &[u8], max: [u32; 2], limit: usize, tga: bool) -> Result<Decoded> {
    let (o, camera) = metadata(data);
    let (mut out, format) = match image::guess_format(data) {
        Ok(F::Gif) => {
            let d = image::codecs::gif::GifDecoder::new(Cursor::new(data))?;
            (animation(d, max, limit)?, "GIF")
        }
        Ok(F::WebP) => {
            let mut d = image::codecs::webp::WebPDecoder::new(Cursor::new(data))?;
            if d.has_animation() {
                (animation(d, max, limit)?, "WebP")
            } else {
                d.set_limits(limits())?;
                (still(d, max, o)?, "WebP")
            }
        }
        _ => {
            let decoder = DECODERS.iter().find(|d| d.accepts(data)).copied()
                .or_else(|| tga.then_some(&Common(F::Tga) as &dyn Decoder))
                .context("Formato desconocido o archivo dañado")?;
            (decoder.decode(data, max, o)?, decoder.name())
        }
    };
    out.meta.camera = camera;
    out.meta.format = format;
    Ok(out)
}
// Clasificación en el hilo de carga, incluso si la extensión está equivocada.
fn is_video(path: &Path, buf: &[u8]) -> bool {
    let n = buf.len().min(128);
    let d = &buf[..n];
    if d.starts_with(b"\x1a\x45\xdf\xa3") || d.get(8..12) == Some(b"AVI ") {
        return true;
    }
    if d.get(4..8) == Some(b"ftyp") {
        let len = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
        return !d.get(8..len.min(n)).is_some_and(|s| {
            s.as_chunks::<4>().0.iter().any(|x| {
                matches!(
                    x,
                    b"avif" | b"avis" | b"mif1" | b"msf1" | b"heic" | b"heix" | b"crx "
                )
            })
        });
    }
    crate::args::video(path)
        && image::guess_format(d).is_err()
        && !d.starts_with(b"II")
        && !d.starts_with(b"MM")
        && !d.starts_with(b"FUJIFILM")
        && !d.starts_with(&[255, 10])
        && d.get(4..8) != Some(b"JXL ")
}
pub fn load_view(
    path: &Path,
    max: [u32; 2],
    stamp: &mut Option<SystemTime>,
    early: impl Fn(Decoded) -> bool,
) -> Option<Result<Decoded>> {
    let mut file = match std::fs::File::open(path) {
        Ok(file) => BufReader::new(file),
        Err(e) => return Some(Err(e).context("No se pudo abrir la foto")),
    };
    if file.fill_buf().is_ok_and(|buf| is_video(path, buf)) {
        return None;
    }
    // Para SVG solo se necesita una miniatura para el historial. Copiar y exportar usan load.
    let bounds = if crate::args::extension(path) == "svg" { [96, 96] } else { max };
    Some(load_file(file, path, bounds, stamp, usize::MAX, early))
}
pub fn load(path: &Path, max: [u32; 2], limit: usize, early: impl Fn(Decoded) -> bool) -> Result<Decoded> {
    let file = std::fs::File::open(path).context("No se pudo abrir la foto")?;
    load_file(BufReader::new(file), path, max, &mut None, limit, early)
}
fn load_file(
    file: BufReader<std::fs::File>,
    path: &Path,
    max: [u32; 2],
    stamp: &mut Option<SystemTime>,
    limit: usize,
    early: impl Fn(Decoded) -> bool,
) -> Result<Decoded> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let metadata = file.get_ref().metadata()?;
        *stamp = metadata.modified().ok();
        let len = metadata.len();
        ensure!(len <= 256 * MIB as u64, "Archivo demasiado grande");
        let mut data = Vec::with_capacity(len as usize);
        file.take(len).read_to_end(&mut data)?;
        // TGA carece de una firma obligatoria.
        let out = decode_file(&data, max, limit, crate::args::extension(path) == "tga")
            .context("Foto dañada o fuera de los límites")?;
        if out.meta.preview && early(out.clone()) {
            #[cfg(feature = "raw")]
            if let Ok(Ok(mut full)) = std::panic::catch_unwind(|| raw::finish(&data, max)) {
                if !out.meta.camera.is_empty() {
                    full.meta.camera = out.meta.camera;
                }
                return Ok(full);
            }
        }
        Ok(out)
    }))
    .unwrap_or_else(|_| anyhow::bail!("Error del decodificador"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn svg_zoom_cruza_bloques() -> Result<()> {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
            <g opacity=".5">
                <rect width="50" height="100" fill="red"/>
                <rect x="50" width="50" height="100" fill="blue"/>
            </g>
        </svg>"#;
        let photo = decode(svg, [100, 100])?;
        let image = SvgView {
            size: [401, 389],
            extent: [5000., 5000.],
            origin: [2115., 1000.],
        }
        .render(photo.meta.vector.as_deref().context("Falta SVG")?)?;
        for row in image.pixels().chunks_exact(401) {
            assert_eq!(row[383].to_array(), [128, 0, 0, 128]);
            assert_eq!(row[384].to_array(), [128, 0, 0, 128]);
            assert_eq!(row[385].to_array(), [0, 0, 128, 128]);
            assert_eq!(row[400].to_array(), [0, 0, 128, 128]);
        }
        Ok(())
    }

    #[test]
    fn svg_transparente() -> Result<()> {
        let svg=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 40"><rect width="40" height="40" fill="red" opacity=".5"/></svg>"#;
        let photo = decode(svg, [40, 40])?;
        assert_eq!(photo.meta.format, "SVG");
        assert_eq!(photo.meta.size, [80, 40]);
        let im = &photo.frames[0].0;
        assert_eq!(im.resolution(), [40, 20]);
        assert_eq!(im.pixels()[5].to_array(), [128, 0, 0, 128]);
        assert_eq!(im.pixels()[25].a(), 0);
        assert!(
            decode(
                br#"<svg xmlns="http://www.w3.org/2000/svg" width="80000" height="1"/>"#,
                [40, 40]
            )
            .is_err()
        );
        Ok(())
    }
    #[test]
    fn promedio_rgb() {
        let im = image::RgbImage::from_fn(4, 2, |x, y| {
            image::Rgb([(x * 30) as u8, (y * 100) as u8, 255])
        });
        let view = reduce_rgb(&im, [2, 1], Orientation::NoTransforms);
        assert_eq!(view.pixels()[0].to_array(), [15, 50, 255, 255]);
        assert_eq!(view.pixels()[1].to_array(), [75, 50, 255, 255]);
        let thin = image::RgbImage::new(1, 4095);
        assert_eq!(reduce_rgb(&thin, [1920, 1080], Orientation::NoTransforms).resolution(), [1, 1080]);
    }
    #[test]
    fn reduccion_con_exif() {
        let im = image::RgbImage::from_fn(13, 9, |x, y| image::Rgb([x as u8, y as u8, 10]));
        for tag in 1..=8 {
            let orientation = Orientation::from_exif(tag).unwrap();
            let mut rotated = DynamicImage::ImageRgb8(im.clone());
            rotated.apply_orientation(orientation);
            let expected = reduce_rgb(rotated.as_rgb8().unwrap(), [6, 6], Orientation::NoTransforms);
            assert_eq!(reduce_rgb(&im, [6, 6], orientation), expected);
        }
    }
    #[test]
    fn monitor_y_orientacion() -> Result<()> {
        for (o, original, reduced) in [
            (Orientation::NoTransforms, [400, 300], [144, 108]),
            (Orientation::Rotate90, [300, 400], [81, 108]),
        ] {
            let photo = Decoded::single(DynamicImage::new_rgb8(400, 300), [192, 108], o)?;
            assert_eq!(photo.meta.size, original);
            assert_eq!(photo.frames[0].0.resolution(), reduced);
        }
        Ok(())
    }
    #[test]
    fn corruptos() {
        for magic in [
            b"GIF89a".as_slice(),
            b"BM",
            b"II*\0",
            b"\xff\xd8\xff",
            b"\x89PNG\r\n\x1a\n",
            b"RIFF0000WEBP",
            b"roto",
        ] {
            assert!(decode(magic, [4096; 2]).is_err());
        }
        assert!(check(60000, 60000).is_err());
    }
    #[test]
    fn jpeg_reducido_conserva_tamano_original() -> Result<()> {
        let mut data = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(800, 600).write_to(&mut data, F::Jpeg)?;
        let view = Jpeg.decode(data.get_ref(), [150, 200], Orientation::Rotate90)?;
        assert_eq!(view.meta.size, [600, 800]);
        assert_eq!(view.frames[0].0.resolution(), [150, 200]);
        Ok(())
    }
    #[test]
    fn por_contenido() -> Result<()> {
        let im = DynamicImage::new_rgb8(64, 32);
        for format in [F::Jpeg, F::Png, F::Gif, F::Bmp, F::WebP, F::Tiff] {
            let mut buf = Cursor::new(Vec::new());
            im.write_to(&mut buf, format)?;
            let image = decode(buf.get_ref(), [32; 2])?;
            assert_eq!(image.meta.size, [64, 32]);
            assert_eq!(image.frames[0].0.pixels().len(), 512);
        }
        Ok(())
    }
}
