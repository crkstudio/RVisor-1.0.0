//! Arte del asistente generado a partir del isotipo propio.
use image::{Rgb, RgbImage};
fn main() -> image::ImageResult<()> {
    let mask = include_bytes!("../marca/simbolo.alpha");
    for (w, h, filename) in [
        (492, 942, "marca/asistente.bmp"),
        (165, 165, "marca/cabecera.bmp"),
    ] {
        let img = RgbImage::from_fn(w, h, |x, y| {
            let u = x as f32 / w as f32;
            let v = y as f32 / h as f32;
            let tall = h > w;
            let mut col = [12., 14., 23.];
            let mut mix = |tint: [f32; 3], factor: f32| {
                for i in 0..3 {
                    col[i] += (tint[i] - col[i]) * factor.clamp(0., 1.);
                }
            };
            let glow = |cx: f32, cy: f32| {
                (-3. * ((u - cx).powi(2) + ((v - cy) * h as f32 / w as f32).powi(2))).exp()
            };
            mix([49., 81., 139.], glow(0.05, 0.44));
            mix([103., 68., 175.], glow(1., 0.82));
            if tall {
                for i in 0..44 {
                    let f = i as f32 / 44.;
                    let wave = 0.74 + 0.145 * (u * 4.8 + f * 1.65).sin() + f * 0.22;
                    let a = (1. - (v - wave).abs() * 560.).max(0.);
                    mix(
                        [116. + 130. * f, 228. - 89. * f, 219. + 36. * f],
                        a * (1. - f * 0.6),
                    );
                }
            }
            let size = if tall { 0.55 } else { 0.74 };
            let lx = (u - 0.5) / size + 0.5;
            let ly = (v - if tall { 0.32 } else { 0.5 }) * h as f32 / w as f32 / size + 0.5;
            if (0.0..1.0).contains(&lx) && (0.0..1.0).contains(&ly) {
                mix(
                    [255.; 3],
                    mask[(ly * 192.) as usize * 192 + (lx * 192.) as usize] as f32 / 255.,
                );
            }
            Rgb(col.map(|v| v as u8))
        });
        img.save(filename)?;
    }
    Ok(())
}
