//! Shared by the egui painter and the standalone Windows icon generator.

pub const ICE: [u8; 3] = [150, 244, 232];
const NAVY: [u8; 3] = [8, 21, 34];

// Clockwise convex contours on a 64-unit grid. A diagonal notch separates
// the cantilevered crossbar from the left stem, even at small sizes.
pub const OUTLINES: [&[(f32, f32)]; 3] = [
    &[(3., 58.), (28., 5.), (36., 5.), (36., 13.5), (15., 58.)],
    &[(28., 5.), (36., 5.), (61., 58.), (49., 58.), (28., 13.5)],
    &[(30., 38.), (45., 38.), (49., 47.), (25.75, 47.)],
];

fn in_mark(x: f32, y: f32) -> bool {
    OUTLINES.iter().any(|points| {
        let mut prev = points[points.len() - 1];
        for &(px, py) in *points {
            if (px - prev.0) * (y - prev.1) < (py - prev.1) * (x - prev.0) {
                return false;
            }
            prev = (px, py);
        }
        true
    })
}

/// Render directly at each requested size with straight alpha. The navy tile
/// keeps the light mark legible on a white desktop or taskbar.
pub fn icon(size: u32) -> Vec<u8> {
    const AA: u32 = 8;
    let step = 64. / (size * AA) as f32;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for row in 0..size {
        for col in 0..size {
            let mut tile = 0;
            let mut ink = 0;
            for sy in 0..AA {
                for sx in 0..AA {
                    let x = ((col * AA + sx) as f32 + 0.5) * step - 32.;
                    let y = ((row * AA + sy) as f32 + 0.5) * step - 32.;
                    let dx = (x.abs() - 18.).max(0.);
                    let dy = (y.abs() - 18.).max(0.);
                    if dx * dx + dy * dy <= 14. * 14. {
                        tile += 1;
                        ink += u32::from(in_mark(x / 0.82 + 32., y / 0.82 + 32.));
                    }
                }
            }
            for (bg, fg) in NAVY.into_iter().zip(ICE) {
                let sum = bg as u32 * (tile - ink) + fg as u32 * ink;
                pixels.push(((sum + tile / 2) / tile.max(1)) as u8);
            }
            pixels.push(((255 * tile + AA * AA / 2) / (AA * AA)) as u8);
        }
    }
    pixels
}
