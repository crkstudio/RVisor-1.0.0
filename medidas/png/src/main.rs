use std::{hint::black_box, io::Cursor, time::Instant};
use zune_core::bytestream::ZCursor;
fn rust(d: &[u8]) -> Vec<u8> {
    let mut r = png::Decoder::new(Cursor::new(d)).read_info().unwrap();
    let mut data = vec![0; r.output_buffer_size().unwrap()];
    r.next_frame(&mut data).unwrap();
    data
}
fn zune(d: &[u8]) -> Vec<u8> {
    zune_png::PngDecoder::new(ZCursor::new(d))
        .decode_raw()
        .unwrap()
}
fn main() {
    for (w, h, n) in [(800, 600, 3), (1920, 1080, 4), (4000, 3000, 3)] {
        let mut input = vec![];
        let mut v = 42u32;
        for y in 0..h {
            for x in 0..w {
                v = v.wrapping_mul(1664525).wrapping_add(1013904223);
                input.extend_from_slice(
                    &[
                        x as u8,
                        y as u8,
                        if w == 4000 {
                            (v >> 24) as u8
                        } else {
                            ((x ^ y) >> 3) as u8
                        },
                        (x / 8) as u8,
                    ][..n],
                );
            }
        }
        let mut buf = vec![];
        {
            let mut e = png::Encoder::new(&mut buf, w, h);
            e.set_color(if n == 3 {
                png::ColorType::Rgb
            } else {
                png::ColorType::Rgba
            });
            e.set_compression(png::Compression::Fast);
            e.write_header().unwrap().write_image_data(&input).unwrap();
        }
        assert!(rust(&buf) == input && zune(&buf) == input);
        let mut results = [vec![], vec![]];
        for i in 0..10 {
            for j in 0..2 {
                let k = (i + j) % 2;
                let t = Instant::now();
                let out = if k == 0 { rust(&buf) } else { zune(&buf) };
                black_box(&out);
                results[k].push(t.elapsed().as_micros());
            }
        }
        for r in &mut results {
            r.sort_unstable();
        }
        println!(
            "{w}x{h} {n} canales, us png={} zune={} {results:?}",
            (results[0][4] + results[0][5]) / 2,
            (results[1][4] + results[1][5]) / 2
        );
    }
}
