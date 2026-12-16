//! One picture from several frames: the last at its full size, and under it, in the order they were
//! kept, what came before: whole frames at a third of their size, and pages as large as they are.
//! Dev only.
//!
//! The PNG is written by hand because no crate we name can make one of another size: GPUI gives a
//! frame as an image that can only be saved as it is.

/// A frame as GPUI draws it, or a part of one: RGBA, rows from the top.
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// How many times smaller a whole frame is kept, so that three go side by side.
const SMALLER: usize = 3;
/// Between the frames, so that nobody takes them for one screen.
const LINE: usize = 4;
const LINE_COLOR: [u8; 3] = [0xAE, 0xCB, 0xFA];
/// Where there is no frame.
const EMPTY: [u8; 3] = [0; 3];

impl Frame {
    /// All of it, at a third of its size.
    pub fn small(&self) -> Frame {
        let (width, height) = (self.width / SMALLER, self.height / SMALLER);
        let mut rgba = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                rgba.extend(self.average(x * SMALLER, y * SMALLER));
            }
        }
        Frame {
            width,
            height,
            rgba,
        }
    }

    /// The part from `x` and `y` to the right, `height` high, as large as it is.
    pub fn right_part(&self, x: usize, y: usize, height: usize) -> Frame {
        let (x, y) = (x.min(self.width), y.min(self.height));
        let height = height.min(self.height - y);
        let rows = self.rgba.chunks_exact(self.width * 4).skip(y).take(height);
        Frame {
            width: self.width - x,
            height,
            rgba: rows.flat_map(|r| &r[x * 4..]).copied().collect(),
        }
    }

    fn average(&self, x: usize, y: usize) -> [u8; 4] {
        let mut sum = [0; 4];
        for y in y..y + SMALLER {
            let from = (y * self.width + x) * 4;
            for p in self.rgba[from..from + SMALLER * 4].as_chunks::<4>().0 {
                for (s, v) in sum.iter_mut().zip(p) {
                    *s += usize::from(*v);
                }
            }
        }
        sum.map(|s| (s / (SMALLER * SMALLER)) as u8)
    }
}

/// The size and the RGB bytes of `last` with `kept` under it, side by side while there is room.
/// None is wider than the last.
pub fn sheet(last: &Frame, kept: &[Frame]) -> (usize, usize, Vec<u8>) {
    let w = last.width;
    // Each with its place, and under them where the next row starts.
    let (mut x, mut y, mut under) = (0, last.height, last.height);
    let mut places = Vec::new();
    for f in kept {
        if x + f.width > w {
            (x, y) = (0, under);
        }
        places.push((x, y, f));
        x += f.width;
        under = under.max(y + f.height);
    }
    let mut rgb = EMPTY.repeat(w * under);
    for (x, y, f) in [(0, 0, last)].into_iter().chain(places) {
        let line = if y == 0 { 0 } else { LINE };
        for (fy, row) in f.rgba.chunks_exact(f.width * 4).enumerate() {
            let to = &mut rgb[((y + fy) * w + x) * 3..][..f.width * 3];
            let pixels = to.as_chunks_mut::<3>().0.iter_mut();
            for (fx, (to, p)) in pixels.zip(row.as_chunks::<4>().0).enumerate() {
                *to = match fx < line || fy < line {
                    true => LINE_COLOR,
                    false => [p[0], p[1], p[2]],
                };
            }
        }
    }
    (w, under, rgb)
}

/// RGB bytes as a PNG.
pub fn png(width: usize, height: usize, rgb: &[u8]) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = Vec::new();
    head.extend((width as u32).to_be_bytes());
    head.extend((height as u32).to_be_bytes());
    // 8 bits each of red, green and blue.
    head.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &head);
    // Each row as its difference from the one above: most of a screen becomes zeros.
    let len = width * 3;
    let mut rows = Vec::with_capacity((len + 1) * height);
    for (y, row) in rgb.chunks_exact(len).enumerate() {
        rows.push(2);
        if y == 0 {
            rows.extend_from_slice(row);
        } else {
            let above = &rgb[(y - 1) * len..y * len];
            rows.extend(row.iter().zip(above).map(|(a, b)| a.wrapping_sub(*b)));
        }
    }
    chunk(&mut out, b"IDAT", &zlib(&rows));
    chunk(&mut out, b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let from = out.len();
    out.extend(kind);
    out.extend(data);
    let mut crc = u32::MAX;
    for b in &out[from..] {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 * (crc & 1));
        }
    }
    out.extend((!crc).to_be_bytes());
}

/// One deflate block with the fixed codes, which only shortens a pixel that repeats (RFC 1951).
fn zlib(data: &[u8]) -> Vec<u8> {
    let mut bits = Bits {
        out: vec![0x78, 0x01],
        ..Default::default()
    };
    // The last block, with the fixed codes.
    bits.put(0b011, 3);
    let mut i = 0;
    while i < data.len() {
        let most = data.len().min(i + 258);
        // The first pixel has none before it.
        let same = |j: &usize| *j >= 3 && data[*j] == data[*j - 3];
        let run = match (i..most).take_while(same).count() {
            0..3 => {
                bits.symbol(u32::from(data[i]));
                i += 1;
                continue;
            }
            258 => 258,
            // The lengths that need no extra bits.
            n => n.min(10),
        };
        bits.symbol(if run == 258 { 285 } else { 254 + run as u32 });
        // Three bytes back.
        bits.code(2, 5);
        i += run;
    }
    bits.symbol(256);
    bits.put(0, 7);
    let (mut a, mut b) = (1u32, 0u32);
    for v in data {
        a = (a + u32::from(*v)) % 65521;
        b = (b + a) % 65521;
    }
    bits.out.extend((b << 16 | a).to_be_bytes());
    bits.out
}

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    held: u32,
    n: u32,
}

impl Bits {
    /// The lowest bit first. Whole bytes go out.
    fn put(&mut self, v: u32, n: u32) {
        self.held |= v << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.held as u8);
            self.held >>= 8;
            self.n -= 8;
        }
    }

    /// A code goes with its highest bit first.
    fn code(&mut self, v: u32, n: u32) {
        self.put(v.reverse_bits() >> (32 - n), n);
    }

    fn symbol(&mut self, s: u32) {
        match s {
            0..144 => self.code(0x30 + s, 8),
            144..256 => self.code(0x190 + s - 144, 9),
            256..280 => self.code(s - 256, 7),
            _ => self.code(0xC0 + s - 280, 8),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{Image, ImageFormat, TestAppContext};

    /// SHOTS-1: what is kept shows under the last frame, and any reader opens the picture.
    #[gpui_kit::test]
    fn kept_frames_show_under_the_last(cx: &mut TestAppContext) {
        let (width, height) = (90, 60);
        let frame = |of: &dyn Fn(usize) -> [u8; 4]| Frame {
            width,
            height,
            rgba: (0..width * height).flat_map(of).collect(),
        };
        // Every byte value, and runs of all lengths.
        let last = frame(&|i| [(i * 7) as u8, (i / 40) as u8, (i * i / 900) as u8, 255]);
        let mut kept: Vec<Frame> = (1..5)
            .map(|n| frame(&|_| [n * 50, 9, n, 255]).small())
            .collect();
        // A page keeps its size: the right half of a frame, without its first ten rows.
        kept.push(last.right_part(45, 10, 50));
        let (w, h, rgb) = sheet(&last, &kept);
        // Three small ones, then one with the page beside it.
        assert_eq!((w, h, rgb.len()), (90, 60 + 20 + 50, 90 * 130 * 3));
        let at = |x: usize, y: usize| &rgb[(y * w + x) * 3..][..3];
        let of = |x: usize, y: usize| &last.rgba[(y * 90 + x) * 4..][..3];
        assert_eq!(at(89, 59), of(89, 59));
        assert_eq!(at(10, 70), [50, 9, 1]);
        assert_eq!(at(40, 70), [100, 9, 2]);
        assert_eq!(at(89, 79), [150, 9, 3]);
        assert_eq!(at(29, 99), [200, 9, 4]);
        assert_eq!(at(31, 70), LINE_COLOR);
        assert_eq!(at(31, 90), LINE_COLOR);
        assert_eq!(at(40, 100), of(45 + 10, 10 + 20));
        assert_eq!(at(74, 129), of(89, 59));
        assert_eq!(at(80, 100), EMPTY);
        assert_eq!(at(10, 110), EMPTY);

        let png = Image::from_bytes(ImageFormat::Png, png(w, h, &rgb));
        let read = cx
            .update(|cx| png.to_image_data(cx.svg_renderer()))
            .unwrap();
        // GPUI keeps it with blue first.
        let read = read.as_bytes(0).unwrap().as_chunks::<4>().0.iter();
        let read: Vec<u8> = read.flat_map(|p| [p[2], p[1], p[0]]).collect();
        assert!(read == rgb, "another picture came back");
    }
}
