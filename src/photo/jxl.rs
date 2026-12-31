use super::*;
pub(super) struct Jxl;
impl Decoder for Jxl {
    fn name(&self) -> &'static str {
        "JPEG XL"
    }
    fn accepts(&self, d: &[u8]) -> bool {
        d.starts_with(&[255, 10]) || d.starts_with(b"\0\0\0\x0cJXL \r\n\x87\n")
    }
    fn decode(&self, d: &[u8], max: [u32; 2], _: Orientation) -> Result<Decoded> {
        let mut r = jxl_oxide::integration::JxlDecoder::new(Cursor::new(d))?;
        r.set_limits(limits())?;
        let (w, h) = r.dimensions();
        check(w, h)?;
        ensure!(
            r.total_bytes() <= 256 * MIB as u64,
            "JPEG XL demasiado grande"
        );
        // El adaptador ya incorpora la orientación del codestream.
        Decoded::single(
            DynamicImage::from_decoder(r)?,
            max,
            Orientation::NoTransforms,
        )
    }
}
#[test]
fn jxl_real() -> Result<()> {
    let d = include_bytes!("../../tests/muestras/fixture.jxl");
    let im = decode(d, [4096; 2])?;
    assert_eq!(im.meta.size, [1920, 1080]);
    assert_eq!(im.meta.format, "JPEG XL");
    assert!(im.frames[0].0.pixels()[0].g().abs_diff(160) < 5);
    assert!(decode(&d[..5], [4096; 2]).is_err());
    Ok(())
}
