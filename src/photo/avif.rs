use super::*;
use rav1d::{
    include::dav1d::{
        data::Dav1dData,
        dav1d::{Dav1dContext, Dav1dSettings},
        headers::*,
        picture::Dav1dPicture,
    },
    src::lib::*,
};
use std::{mem::MaybeUninit, ptr::NonNull};
pub(super) struct Avif;
#[derive(Default)]
struct Frame {
    ctx: Option<Dav1dContext>,
    packet: Dav1dData,
    pic: Dav1dPicture,
}
impl Drop for Frame {
    fn drop(&mut self) {
        // Cada parámetro nace vacío o pertenece a este contexto. Liberar en orden inverso.
        unsafe {
            dav1d_picture_unref(Some(NonNull::from(&mut self.pic)));
            dav1d_data_unref(Some(NonNull::from(&mut self.packet)));
            if self.ctx.is_some() {
                dav1d_close(Some(NonNull::from(&mut self.ctx)));
            }
        }
    }
}
impl Frame {
    fn read(data: &[u8]) -> Result<Self> {
        ensure!(!data.is_empty(), "AV1 vacío");
        let mut f = Self::default();
        // API con ABI C implementada en Rust. El buffer asignado pertenece a rav1d.
        unsafe {
            let mut s = MaybeUninit::<Dav1dSettings>::uninit();
            dav1d_default_settings(NonNull::from(&mut s).cast());
            let mut s = s.assume_init();
            s.frame_size_limit = 64_000_000;
            s.n_threads = 1;
            s.max_frame_delay = 1;
            ensure!(
                dav1d_open(Some(NonNull::from(&mut f.ctx)), Some(NonNull::from(&mut s))).0 == 0,
                "No se pudo iniciar AV1"
            );
            let packet = Some(NonNull::from(&mut f.packet));
            let dst = dav1d_data_create(packet, data.len());
            ensure!(!dst.is_null(), "Sin memoria para AV1");
            std::ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len());
            ensure!(dav1d_send_data(f.ctx, packet).0 == 0, "Datos AV1 inválidos");
            ensure!(
                dav1d_get_picture(f.ctx, Some(NonNull::from(&mut f.pic))).0 == 0,
                "AV1 incompleto"
            );
        }
        let p = &f.pic.p;
        check(p.w as u32, p.h as u32)?;
        ensure!(
            matches!(p.bpc, 8 | 10 | 12) && p.layout <= DAV1D_PIXEL_LAYOUT_I444,
            "AV1 no compatible"
        );
        Ok(f)
    }
    fn plane(&self, k: usize) -> Result<Plane<'_>> {
        let p = &self.pic;
        let sx = usize::from(
            k != 0
                && matches!(
                    p.p.layout,
                    DAV1D_PIXEL_LAYOUT_I420 | DAV1D_PIXEL_LAYOUT_I422
                ),
        );
        let sy = usize::from(k != 0 && p.p.layout == DAV1D_PIXEL_LAYOUT_I420);
        let stride = usize::try_from(p.stride[k.min(1)])?;
        let bytes = if p.p.bpc == 8 { 1 } else { 2 };
        let row = (p.p.w as usize).div_ceil(1 << sx) * bytes;
        let height = (p.p.h as usize).div_ceil(1 << sy);
        ensure!(stride >= row && stride <= 1024 * 1024, "Paso AV1 inválido");
        let ptr = p.data[k].context("Falta plano AV1")?;
        // El asignador predeterminado de rav1d reserva cada plano hasta la última
        // muestra de la última fila. La vista no sobrevive al Frame.
        let buf = unsafe {
            std::slice::from_raw_parts(ptr.as_ptr().cast::<u8>(), (height - 1) * stride + row)
        };
        Ok(Plane {
            buf,
            stride,
            sx,
            sy,
            bytes,
        })
    }
}
struct Plane<'a> {
    buf: &'a [u8],
    stride: usize,
    sx: usize,
    sy: usize,
    bytes: usize,
}
impl Plane<'_> {
    fn get(&self, x: usize, y: usize) -> f32 {
        let idx = (y >> self.sy) * self.stride + (x >> self.sx) * self.bytes;
        if self.bytes == 1 {
            self.buf[idx] as f32
        } else {
            u16::from_le_bytes([self.buf[idx], self.buf[idx + 1]]) as f32
        }
    }
}
fn rgba(frame: &Frame, alpha: Option<&Frame>, premul: bool) -> Result<DynamicImage> {
    let p = &frame.pic;
    let (w, h) = (p.p.w as u32, p.p.h as u32);
    // El encabezado sigue vivo mientras exista la referencia de la imagen.
    let hdr = unsafe { p.seq_hdr.context("Sin cabecera AV1")?.as_ref() };
    let l = frame.plane(0)?;
    let chroma = if p.p.layout != DAV1D_PIXEL_LAYOUT_I400 {
        Some((frame.plane(1)?, frame.plane(2)?))
    } else {
        None
    };
    let mask = if let Some(a) = alpha {
        ensure!(
            a.pic.p.w == p.p.w && a.pic.p.h == p.p.h,
            "Alfa incompatible"
        );
        Some((a.plane(0)?, ((1 << a.pic.p.bpc) - 1) as f32))
    } else {
        None
    };
    let m = ((1 << p.p.bpc) - 1) as f32;
    let scale = (1 << (p.p.bpc - 8)) as f32;
    let (base, range, crange) = if hdr.color_range != 0 {
        (0., m, m)
    } else {
        (16. * scale, 219. * scale, 224. * scale)
    };
    let (kr, kb) = match hdr.mtrx {
        DAV1D_MC_BT709 => (0.2126, 0.0722),
        DAV1D_MC_BT2020_NCL => (0.2627, 0.0593),
        _ => (0.299, 0.114),
    };
    let mut pixels = image::RgbaImage::new(w, h);
    for (x, y, out) in pixels.enumerate_pixels_mut() {
        let (x, y) = (x as usize, y as usize);
        let a = mask.as_ref().map_or(1., |(v, max)| v.get(x, y) / max);
        let lum = (l.get(x, y) - base) / range;
        let [r, g, b] = if let Some((cb, cr)) = &chroma {
            let u = cb.get(x, y);
            let v = cr.get(x, y);
            if hdr.mtrx == DAV1D_MC_IDENTITY {
                [v / m, lum, u / m]
            } else {
                let r = lum + 2. * (1. - kr) * (v - 128. * scale) / crange;
                let b = lum + 2. * (1. - kb) * (u - 128. * scale) / crange;
                [r, (lum - kr * r - kb * b) / (1. - kr - kb), b]
            }
        } else {
            [lum; 3]
        };
        let gain = if premul && a > 0. { 255. / a } else { 255. };
        *out = image::Rgba([
            (r * gain).round() as u8,
            (g * gain).round() as u8,
            (b * gain).round() as u8,
            (a * 255.).round() as u8,
        ]);
    }
    Ok(pixels.into())
}
impl Decoder for Avif {
    fn name(&self) -> &'static str {
        "AVIF"
    }
    fn accepts(&self, d: &[u8]) -> bool {
        d.get(4..8) == Some(b"ftyp")
            && d.get(8..).is_some_and(|b| {
                b.as_chunks::<4>()
                    .0
                    .iter()
                    .take(12)
                    .any(|brand| brand == b"avif" || brand == b"avis")
            })
    }
    fn decode(&self, d: &[u8], max: [u32; 2], o: Orientation) -> Result<Decoded> {
        let items = avif_parse::AvifData::from_reader(&mut Cursor::new(d))?;
        let meta = items.primary_item_metadata()?;
        check(meta.max_frame_width.get(), meta.max_frame_height.get())?;
        let color = Frame::read(&items.primary_item)?;
        let alpha = items
            .alpha_item
            .as_ref()
            .map(|a| Frame::read(a))
            .transpose()?;
        let premul = items.premultiplied_alpha;
        drop(items);
        let image = rgba(&color, alpha.as_ref(), premul)?;
        drop((color, alpha));
        Decoded::single(image, max, o)
    }
}
#[test]
fn avif_real() -> Result<()> {
    let d = include_bytes!("../../tests/muestras/fixture.avif");
    let im = decode(d, [4096; 2])?;
    assert_eq!(im.meta.size, [1920, 1080]);
    assert_eq!(im.meta.format, "AVIF");
    assert!(im.frames[0].0.pixels()[0].g().abs_diff(160) < 6);
    assert!(decode(&d[..28], [4096; 2]).is_err());
    Ok(())
}
#[test]
fn alpha_real() -> Result<()> {
    let d = include_bytes!("../../tests/muestras/alpha.avif");
    let im = decode(d, [4096; 2])?;
    assert_eq!(im.meta.size, [128, 96]);
    let a = im.frames[0].0.pixels()[0].a();
    assert!((110..=145).contains(&a), "{a}");
    Ok(())
}
