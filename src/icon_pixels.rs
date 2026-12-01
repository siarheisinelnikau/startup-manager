//! Application identity shared by the resource compiler and window host.
pub const SIZES: [u32; 7] = [16, 20, 24, 32, 48, 64, 256];
const TILE: [u8; 3] = [55, 88, 157];
const ARROW: [u8; 3] = [247, 250, 255];
// Quarter-pixel coverage keeps the diagonal and rounded corners clear in the 16 px icon.
const SAMPLES: [f32; 4] = [0.125, 0.375, 0.625, 0.875];

pub fn rgba(size: u32) -> Vec<u8> {
    let scale = 32. / size as f32;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let mut covered = 0u16;
            let mut arrow = 0u16;
            for dy in SAMPLES {
                for dx in SAMPLES {
                    let px = (x as f32 + dx) * scale;
                    let py = (y as f32 + dy) * scale;
                    // A 28 px tile in the 32-unit design leaves a transparent outer margin.
                    let cx = ((px - 16.).abs() - 8.5).max(0.);
                    let cy = ((py - 16.).abs() - 8.5).max(0.);
                    if cx * cx + cy * cy <= 5.5 * 5.5 {
                        covered += 1;
                        if near_stroke([px, py], [10., 22.], [22., 10.])
                            || near_stroke([px, py], [14.5, 10.], [22., 10.])
                            || near_stroke([px, py], [22., 10.], [22., 17.5])
                        {
                            arrow += 1;
                        }
                    }
                }
            }
            if covered == 0 {
                pixels.extend_from_slice(&[0; 4]);
                continue;
            }
            for (base, mark) in TILE.into_iter().zip(ARROW) {
                let channel = u16::from(base) * (covered - arrow) + u16::from(mark) * arrow;
                pixels.push(channel.div_ceil(covered) as u8);
            }
            let total = (SAMPLES.len() * SAMPLES.len()) as u16;
            pixels.push((covered * 255).div_ceil(total) as u8);
        }
    }
    pixels
}

fn near_stroke([x, y]: [f32; 2], [ax, ay]: [f32; 2], [bx, by]: [f32; 2]) -> bool {
    let dx = bx - ax;
    let dy = by - ay;
    let along = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    let x = x - (ax + along * dx);
    let y = y - (ay + along * dy);
    // A four-unit stroke survives rasterization as two pixels in the smallest icon.
    x * x + y * y <= 2. * 2.
}

#[allow(dead_code)] // Also compiled by build.rs.
pub fn ico() -> Vec<u8> {
    let mut output = vec![0, 0, 1, 0];
    output.extend_from_slice(&(SIZES.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * SIZES.len();
    let mut images = Vec::new();
    for size in SIZES {
        let rgba = rgba(size);
        let stride = size.div_ceil(32) * 4;
        let mut image = Vec::new();
        for value in [40u32, size, size * 2] {
            image.extend_from_slice(&value.to_le_bytes());
        }
        image.extend_from_slice(&1u16.to_le_bytes());
        image.extend_from_slice(&32u16.to_le_bytes());
        for value in [0, size * size * 4 + stride * size, 0, 0, 0, 0] {
            image.extend_from_slice(&value.to_le_bytes());
        }
        for y in (0..size).rev() {
            for x in 0..size {
                let i = ((y * size + x) * 4) as usize;
                image.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
            }
        }
        for y in (0..size).rev() {
            let mut mask = vec![0u8; stride as usize];
            for x in 0..size {
                if rgba[((y * size + x) * 4 + 3) as usize] == 0 {
                    mask[(x / 8) as usize] |= 0x80 >> (x % 8);
                }
            }
            image.extend(mask);
        }
        let side = if size == 256 { 0 } else { size as u8 };
        output.extend_from_slice(&[side, side, 0, 0]);
        output.extend_from_slice(&1u16.to_le_bytes());
        output.extend_from_slice(&32u16.to_le_bytes());
        output.extend_from_slice(&(image.len() as u32).to_le_bytes());
        output.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += image.len();
        images.push(image);
    }
    for image in images {
        output.extend(image);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn icon_has_visible_artwork_and_transparent_padding_at_every_native_size() {
        for size in SIZES {
            let image = rgba(size);
            let visible = image
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] == 255)
                .count();
            assert!(visible > (size * size / 3) as usize);
            assert_eq!(image[3], 0);
            assert!(image.as_chunks::<4>().0.contains(&[247, 250, 255, 255]));
        }
        assert_eq!(&ico()[..6], &[0, 0, 1, 0, 7, 0]);
    }
}
