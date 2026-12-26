//! Turns any website's icon into an app icon that fills its rounded square, the way macOS draws them.
//! A full picture fills it edge to edge. A bare logo gets a background and some room around it.
use image::{imageops, Rgba, RgbaImage};

const SIZE: u32 = 256;

/// A finished 256 pixel PNG, or nothing when the picture can't be used.
pub fn finish(bytes: &[u8]) -> Option<Vec<u8>> {
    let kind = image::guess_format(bytes).ok()?;
    let mut r = image::ImageReader::with_format(std::io::Cursor::new(bytes), kind);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    r.limits(limits);
    let art = trim(&r.decode().ok()?.to_rgba8())?;
    let mut out = RgbaImage::new(SIZE, SIZE);
    let edge = solid(&art);
    let (top, bottom) = match edge {
        Some(c) => c,
        // A white logo needs something dark behind it, everything else sits on white.
        None if light(&art) > 0.82 => ([64, 66, 76], [22, 23, 28]),
        None => ([255, 255, 255], [236, 237, 242]),
    };
    for (_, y, p) in out.enumerate_pixels_mut() {
        let t = y as f32 / (SIZE - 1) as f32;
        let m = |i: usize| (top[i] as f32 + (bottom[i] as f32 - top[i] as f32) * t).round() as u8;
        *p = Rgba([m(0), m(1), m(2), 255]);
    }
    let w = if edge.is_some() { SIZE } else { SIZE * 66 / 100 };
    let art = imageops::resize(&art, w, w, imageops::FilterType::Lanczos3);
    let at = ((SIZE - w) / 2) as i64;
    imageops::overlay(&mut out, &art, at, at);
    round(&mut out, edge.is_none());
    let mut png = std::io::Cursor::new(vec![]);
    out.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

/// Cuts away empty borders and makes it square again.
fn trim(i: &RgbaImage) -> Option<RgbaImage> {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, p) in i.enumerate_pixels() {
        if p[3] > 24 {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
    }
    if x0 > x1 || y0 > y1 {
        return None;
    }
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let s = w.max(h);
    if s < 16 {
        return None;
    }
    let mut o = RgbaImage::new(s, s);
    let part = imageops::crop_imm(i, x0, y0, w, h).to_image();
    imageops::overlay(&mut o, &part, ((s - w) / 2) as i64, ((s - h) / 2) as i64);
    Some(o)
}

/// The colors at the top and bottom edge when the picture already is a filled tile or disc.
fn solid(i: &RgbaImage) -> Option<([u8; 3], [u8; 3])> {
    let s = i.width();
    let full = i.pixels().filter(|p| p[3] > 200).count() as f32 / (s * s) as f32;
    let near = (s / 24).max(1);
    let mid = [(s / 2, near), (s / 2, s - 1 - near), (near, s / 2), (s - 1 - near, s / 2)];
    // A disc covers 78 percent of its square, and touches the middle of each side.
    if full < 0.74 || mid.iter().any(|(x, y)| i.get_pixel(*x, *y)[3] < 200) {
        return None;
    }
    let mix = |y: u32| {
        let (mut sum, mut n) = ([0u32; 3], 0);
        for x in s * 2 / 5..s * 3 / 5 + 1 {
            let p = i.get_pixel(x.min(s - 1), y);
            if p[3] > 200 {
                (0..3).for_each(|k| sum[k] += p[k] as u32);
                n += 1;
            }
        }
        sum.map(|c| (c / n.max(1)) as u8)
    };
    Some((mix(near), mix(s - 1 - near)))
}

/// How light the visible part is, from 0 to 1.
fn light(i: &RgbaImage) -> f32 {
    let (mut sum, mut n) = (0.0, 0.0);
    for p in i.pixels().filter(|p| p[3] > 120) {
        sum += (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
        n += 1.0;
    }
    if n > 0.0 {
        sum / n
    } else {
        0.0
    }
}

/// Rounds the corners with one smooth curve, and draws a hairline so white doesn't melt into white.
fn round(i: &mut RgbaImage, line: bool) {
    let half = SIZE as f32 / 2.0;
    let inside =
        |x: f32, y: f32, r: f32| ((x - half).abs() / r).powi(5) + ((y - half).abs() / r).powi(5) <= 1.0;
    for (x, y, p) in i.enumerate_pixels_mut() {
        let (mut a, mut b) = (0, 0);
        for sy in 0..4 {
            for sx in 0..4 {
                let (fx, fy) = (x as f32 + (sx as f32 + 0.5) / 4.0, y as f32 + (sy as f32 + 0.5) / 4.0);
                a += inside(fx, fy, half) as u32;
                b += inside(fx, fy, half - 1.5) as u32;
            }
        }
        if line {
            let k = 1.0 - (a - b) as f32 / 16.0 * 0.12;
            (0..3).for_each(|c| p[c] = (p[c] as f32 * k) as u8);
        }
        p[3] = (a * 255 / 16) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(f: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let i = RgbaImage::from_fn(96, 96, |x, y| Rgba(f(x, y)));
        let mut c = std::io::Cursor::new(vec![]);
        i.write_to(&mut c, image::ImageFormat::Png).unwrap();
        c.into_inner()
    }
    fn at(b: &[u8], x: u32, y: u32) -> [u8; 4] {
        image::load_from_memory(b).unwrap().to_rgba8().get_pixel(x, y).0
    }

    #[test]
    fn fills_discs_and_backs_logos() {
        let disc = |x: u32, y: u32| (x as i32 - 48).pow(2) + (y as i32 - 48).pow(2) < 47 * 47;
        let d = finish(&png(|x, y| if disc(x, y) { [20, 90, 230, 255] } else { [0; 4] })).unwrap();
        assert_eq!(at(&d, 30, 30)[..3], [20, 90, 230], "the corner of a disc is filled with its color");
        assert_eq!(at(&d, 0, 0)[3], 0, "and the tile is rounded");
        let bar = |c: [u8; 4]| finish(&png(|x, _| if (40..56).contains(&x) { c } else { [0; 4] })).unwrap();
        assert!(at(&bar([200, 0, 0, 255]), 20, 128)[0] > 240, "a logo sits on white");
        assert!(at(&bar([255, 255, 255, 255]), 20, 128)[0] < 90, "a white logo sits on dark");
        assert!(finish(b"nope").is_none() && finish(&png(|_, _| [0; 4])).is_none());
    }
}
