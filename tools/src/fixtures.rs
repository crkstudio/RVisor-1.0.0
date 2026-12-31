use super::*;
pub fn clips() -> Result<()> {
    fs::create_dir_all("vendor/videos")?;
    let input = "vendor/videos/test.mp4";
    if !Path::new(input).exists() {
        run(Command::new("ffmpeg").args(["-n","-f","lavfi","-i","testsrc2=size=1920x1080:rate=30","-f","lavfi","-i","sine=frequency=400:duration=8","-filter:a","volume=0.03","-vf","drawbox=x=0:y=0:w=iw:h=ih:color=0x12dfaf:t=50,drawbox=x=350:y=300:w=300:h=480:color=0x12dfaf:t=fill","-t","8","-preset","ultrafast","-c:v","libx264","-pix_fmt","yuv420p","-c:a","aac",input]))?;
    }
    for extension in ["mov", "mkv", "avi", "webm"] {
        let file = format!("vendor/videos/test.{extension}");
        if Path::new(&file).exists() {
            continue;
        }
        let mut c = Command::new("ffmpeg");
        c.args(["-n", "-i", input]);
        if extension == "webm" {
            c.args([
                "-t",
                "3",
                "-c:v",
                "libvpx-vp9",
                "-deadline",
                "realtime",
                "-cpu-used",
                "8",
                "-c:a",
                "libopus",
            ]);
        } else {
            c.args(["-c", "copy"]);
        }
        run(c.arg(file))?;
    }
    Ok(())
}
// TIFF clásico de una tira con un SubIFD RAW opcional.
type Tag = (u16, u16, Vec<u8>);
fn longs(id: u16, kind: u16, values: &[u32]) -> Tag {
    (
        id,
        kind,
        values.iter().flat_map(|n| n.to_le_bytes()).collect(),
    )
}
fn shorts(id: u16, values: &[u16]) -> Tag {
    (id, 3, values.iter().flat_map(|n| n.to_le_bytes()).collect())
}
fn ifd(buf: &mut Vec<u8>, mut tags: Vec<Tag>, pixels: &[u8]) -> usize {
    let offset = buf.len();
    tags.extend([longs(273, 4, &[0]), longs(279, 4, &[pixels.len() as u32])]);
    tags.sort_by_key(|t| t.0);
    buf.extend((tags.len() as u16).to_le_bytes());
    buf.resize(offset + 6 + 12 * tags.len(), 0);
    let mut strip = 0;
    for (i, (id, ty, value)) in tags.into_iter().enumerate() {
        let p = offset + 2 + i * 12;
        buf[p..p + 2].copy_from_slice(&id.to_le_bytes());
        buf[p + 2..p + 4].copy_from_slice(&ty.to_le_bytes());
        let count = value.len()
            / match ty {
                3 => 2,
                4 => 4,
                5 | 10 => 8,
                _ => 1,
            };
        buf[p + 4..p + 8].copy_from_slice(&(count as u32).to_le_bytes());
        if id == 273 {
            strip = p + 8;
        }
        if value.len() <= 4 {
            buf[p + 8..p + 8 + value.len()].copy_from_slice(&value);
        } else {
            let start = buf.len() as u32;
            buf[p + 8..p + 12].copy_from_slice(&start.to_le_bytes());
            buf.extend(value);
            if buf.len() % 2 != 0 {
                buf.push(0);
            }
        }
    }
    let start = buf.len() as u32;
    buf[strip..strip + 4].copy_from_slice(&start.to_le_bytes());
    buf.extend(pixels);
    offset
}
pub fn dng() -> Result<()> {
    let common = vec![
        (50706, 1, vec![1, 4, 0, 0]),
        (50707, 1, vec![1, 1, 0, 0]),
        (271, 2, b"Visor\0".to_vec()),
        (272, 2, b"Prueba\0".to_vec()),
        (50708, 2, b"Visor Prueba\0".to_vec()),
        shorts(50778, &[21]),
        longs(
            50721,
            10,
            &[1, 1, 0, 1, 0, 1, 0, 1, 1, 1, 0, 1, 0, 1, 0, 1, 1, 1],
        ),
        longs(50728, 5, &[1, 1, 1, 1, 1, 1]),
    ];
    let raw: Vec<_> = (0..640 * 480)
        .flat_map(|i| [22000u16, 20000, 20000, 15000][i % 2 + 2 * ((i / 640) % 2)].to_le_bytes())
        .collect();
    for preview in [false, true] {
        let mut data = b"II*\0\0\0\0\0".to_vec();
        let mut tags = vec![
            longs(256, 4, &[640]),
            longs(257, 4, &[480]),
            shorts(258, &[16]),
            shorts(259, &[1]),
            shorts(262, &[32803]),
            shorts(277, &[1]),
            longs(278, 4, &[480]),
            shorts(33421, &[2, 2]),
            (33422, 1, vec![0, 1, 1, 2]),
            longs(50717, 4, &[65535]),
        ];
        if !preview {
            tags.extend(common.clone());
        }
        let mut first = ifd(&mut data, tags, &raw);
        if preview {
            let mut tags = common.clone();
            tags.extend([
                longs(254, 4, &[1]),
                longs(256, 4, &[80]),
                longs(257, 4, &[60]),
                shorts(258, &[8, 8, 8]),
                shorts(259, &[1]),
                shorts(262, &[2]),
                shorts(277, &[3]),
                longs(278, 4, &[60]),
                shorts(284, &[1]),
                longs(330, 4, &[first as u32]),
            ]);
            first = ifd(&mut data, tags, &[45, 108, 224].repeat(80 * 60));
        }
        data[4..8].copy_from_slice(&(first as u32).to_le_bytes());
        fs::write(
            if preview {
                "tests/muestras/preview.dng"
            } else {
                "tests/muestras/full.dng"
            },
            data,
        )?;
    }
    Ok(())
}
