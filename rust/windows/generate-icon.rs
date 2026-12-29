//! Produce the MSI shortcut and Installed Apps icon without an image toolchain.
#[path = "../aion-native/src/brand/mark.rs"]
mod mark;

use std::{env, fs, io};

const SIZES: [u32; 10] = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];

fn main() -> io::Result<()> {
    let path = env::args_os().nth(1).expect("Expected output .ico path");
    let mut ico = vec![0, 0, 1, 0, SIZES.len() as u8, 0];
    let mut offset = 6 + 16 * SIZES.len() as u32;
    let mut frames = Vec::new();
    for size in SIZES {
        // Each image is a bottom-up 32-bit BGRA bitmap followed by a
        // monochrome transparency mask with DWORD-aligned scanlines.
        let mask_stride = size.div_ceil(32) * 4;
        let bytes = size * (size * 4 + mask_stride);
        // Width and height are encoded as zero for a 256-pixel image.
        ico.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((40 + bytes).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += 40 + bytes;

        // BITMAPINFOHEADER includes both the image and the mask in its height.
        for field in [40, size, 2 * size, (32 << 16) | 1, 0, bytes, 0, 0, 0, 0] {
            frames.extend(field.to_le_bytes());
        }
        let mut mask = vec![0u8; (mask_stride * size) as usize];
        let rgba = mark::icon(size);
        for (y, row) in rgba.rchunks_exact(size as usize * 4).enumerate() {
            for (x, px) in row.chunks_exact(4).enumerate() {
                frames.extend([px[2], px[1], px[0], px[3]]);
                if px[3] == 0 {
                    mask[y * mask_stride as usize + x / 8] |= 0x80 >> (x % 8);
                }
            }
        }
        frames.extend(mask);
    }
    ico.extend(frames);
    fs::write(path, ico)
}
