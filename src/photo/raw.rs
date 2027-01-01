use super::*;
use rawler::{decoders::RawDecodeParams, imgop::develop::RawDevelop, rawsource::RawSource};
pub(super) struct Raw;

// Leer solo IFD y sub-IFD acotados. Muchos RAW comparten la firma del TIFF.
fn tiff_raw(d: &[u8]) -> Result<bool> {
    let le = d.starts_with(b"II");
    let short = |p: usize| -> Result<u16> {
        let b = d.get(p..p + 2).context("IFD corto")?.try_into()?;
        Ok(if le {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let long = |p: usize| -> Result<u32> {
        let b = d.get(p..p + 4).context("IFD corto")?.try_into()?;
        Ok(if le {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    };
    let mut offsets = vec![long(4)? as usize];
    let mut raw = false;
    for _ in 0..32 {
        let Some(pos) = offsets.pop() else { break };
        let n = short(pos)? as usize;
        ensure!(n <= 4096, "Demasiadas etiquetas");
        let mut size = [0u32; 2];
        for i in 0..n {
            let p = pos + 2 + 12 * i;
            let tag = short(p)?;
            let ty = short(p + 2)?;
            let count = long(p + 4)? as usize;
            let v = if ty == 3 {
                short(p + 8)? as u32
            } else {
                long(p + 8)?
            };
            match tag {
                256 | 257 => size[tag as usize - 256] = v,
                262 if matches!(v, 32803 | 34892) => raw = true,
                50706 | 33422 => raw = true,
                330 if count <= 32 => {
                    for j in 0..count {
                        offsets.push(if count == 1 {
                            v
                        } else {
                            long(v as usize + 4 * j)?
                        } as usize)
                    }
                }
                _ => {}
            }
        }
        if !size.contains(&0) {
            check(size[0], size[1])?;
        }
        let next = long(pos + 2 + 12 * n)?;
        if next != 0 {
            offsets.push(next as usize)
        }
    }
    ensure!(offsets.is_empty(), "Demasiados IFD");
    Ok(raw)
}
fn tiff(d: &[u8]) -> bool {
    d.starts_with(b"II*\0") || d.starts_with(b"MM\0*")
}
impl Decoder for Raw {
    fn name(&self) -> &'static str {
        "RAW"
    }
    fn accepts(&self, d: &[u8]) -> bool {
        d.starts_with(b"FUJIFILMCCD-RAW")
            || d.starts_with(b"IIU\0")
            || d.starts_with(b"IIRO")
            || d.starts_with(b"IIRS")
            || d.starts_with(b"MMOR")
            || d.starts_with(b"II\x1a\0\0\0HEAPCCDR")
            || d.get(4..12) == Some(b"ftypcrx ")
            || d.get(8..12) == Some(b"CR\x02\0")
            || tiff(d) && tiff_raw(d).unwrap_or(false)
    }
    fn decode(&self, data: &[u8], max: [u32; 2], o: Orientation) -> Result<Decoded> {
        if tiff(data) {
            tiff_raw(data)?;
        }
        let src = RawSource::new_from_slice(data);
        let decoder = rawler::get_decoder(&src)?;
        let params = RawDecodeParams::default();
        for kind in 0..3 {
            let preview = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match kind {
                0 => decoder.preview_image(&src, &params),
                1 => decoder.full_image(&src, &params),
                _ => decoder.thumbnail_image(&src, &params),
            }));
            if let Ok(Ok(Some(im))) = preview
                && let Ok(mut out) = Decoded::single(im, max, o)
            {
                out.meta.preview = true;
                return Ok(out);
            }
        }
        develop(&src, max, o)
    }
}
fn develop(src: &RawSource, max: [u32; 2], o: Orientation) -> Result<Decoded> {
    let raw = rawler::decode(src, &RawDecodeParams::default())?;
    check(raw.width.try_into()?, raw.height.try_into()?)?;
    let o = Orientation::from_exif(raw.orientation.to_u16() as u8)
        .filter(|x| *x != Orientation::NoTransforms)
        .unwrap_or(o);
    let developed = RawDevelop::default().develop_intermediate(&raw)?;
    let model = raw.clean_model.clone();
    drop(raw);
    let image = developed
        .to_dynamic_image()
        .context("No se pudo revelar el RAW")?;
    let mut result = Decoded::single(image, max, o)?;
    result.meta.format = "RAW";
    result.meta.camera = model;
    Ok(result)
}
pub(super) fn finish(data: &[u8], max: [u32; 2]) -> Result<Decoded> {
    develop(&RawSource::new_from_slice(data), max, metadata(data).0)
}
#[test]
fn dng() -> Result<()> {
    let d = include_bytes!("../../tests/muestras/preview.dng");
    let preview = decode(d, [4096; 2])?;
    assert!(preview.meta.preview);
    assert_eq!(preview.meta.size, [80, 60]);
    assert_eq!(preview.frames[0].0.pixels()[0].b(), 224);
    assert_eq!(finish(d, [4096; 2])?.meta.size, [640, 480]);
    let full = decode(include_bytes!("../../tests/muestras/full.dng"), [4096; 2])?;
    assert!(!full.meta.preview);
    assert_eq!(full.meta.size, [640, 480]);
    assert!(decode(&d[..24], [4096; 2]).is_err());
    Ok(())
}
