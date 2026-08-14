//! The tray icon's artwork, drawn rather than shipped.
//!
//! A generated icon avoids an asset pipeline and a second file to keep in sync
//! with the binary, and it can be unit tested — which matters more than it
//! sounds, because a malformed RGBA buffer shows up as an invisible tray icon
//! and nothing else.
//!
//! The mark is the product: a rounded tile with the action bar sitting on it.

/// Side length. 32px is what the notification area asks for at 200% scale, and
/// Windows downsamples cleanly from there.
pub const SIZE: u32 = 32;

/// Tile colour.
const TILE: [f32; 3] = [0.29, 0.40, 0.94];
/// The bar drawn on top.
const BAR: [f32; 3] = [1.0, 1.0, 1.0];

/// Render the icon as straight (non-premultiplied) RGBA, row-major.
pub fn rgba() -> Vec<u8> {
    let size = SIZE as f32;
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);

    for y in 0..SIZE {
        for x in 0..SIZE {
            // Sample at pixel centres, so the shape is symmetric about the
            // middle of the image rather than off by half a pixel.
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;

            let tile = rounded_rect(px, py, size / 2.0, size / 2.0, 15.0, 15.0, 7.0);
            let bar = rounded_rect(px, py, size / 2.0, size / 2.0, 9.5, 3.5, 3.0);

            // The bar over the tile, then the pair over transparency.
            let mut rgb = [0.0f32; 3];
            for c in 0..3 {
                rgb[c] = TILE[c] * (1.0 - bar) + BAR[c] * bar;
            }
            let alpha = tile;

            for channel in rgb {
                pixels.push((channel * 255.0).round().clamp(0.0, 255.0) as u8);
            }
            pixels.push((alpha * 255.0).round().clamp(0.0, 255.0) as u8);
        }
    }
    pixels
}

/// Coverage of a rounded rectangle at a point, in `0.0..=1.0`.
///
/// The usual signed-distance formulation. Taking coverage as `0.5 - distance`
/// clamped to the unit interval gives one pixel of antialiasing along the edge,
/// which is the difference between a crisp tile and a jagged one.
fn rounded_rect(px: f32, py: f32, cx: f32, cy: f32, half_w: f32, half_h: f32, r: f32) -> f32 {
    let dx = (px - cx).abs() - (half_w - r);
    let dy = (py - cy).abs() - (half_h - r);
    let outside = dx.max(0.0).hypot(dy.max(0.0));
    let inside = dx.max(dy).min(0.0);
    let distance = outside + inside - r;
    (0.5 - distance).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(data: &[u8], x: u32, y: u32) -> [u8; 4] {
        let i = ((y * SIZE + x) * 4) as usize;
        [data[i], data[i + 1], data[i + 2], data[i + 3]]
    }

    /// A buffer of the wrong length is accepted by the tray API and then simply
    /// never appears, so the size is worth asserting.
    #[test]
    fn the_buffer_is_exactly_four_bytes_per_pixel() {
        assert_eq!(rgba().len(), (SIZE * SIZE * 4) as usize);
    }

    #[test]
    fn the_corners_are_transparent_and_the_middle_is_not() {
        let data = rgba();
        assert_eq!(pixel(&data, 0, 0)[3], 0, "top-left corner is rounded off");
        assert_eq!(pixel(&data, SIZE - 1, SIZE - 1)[3], 0);
        assert_eq!(pixel(&data, SIZE / 2, SIZE / 2)[3], 255);
    }

    #[test]
    fn the_bar_sits_on_the_tile() {
        let data = rgba();
        let centre = pixel(&data, SIZE / 2, SIZE / 2);
        assert_eq!(centre, [255, 255, 255, 255], "the bar is white");

        // Above the bar, still inside the tile.
        let above = pixel(&data, SIZE / 2, 4);
        assert_eq!(above[3], 255, "still opaque");
        assert!(above[2] > above[0], "and still the tile colour");
    }

    /// Antialiasing is the whole reason for the distance field; without it the
    /// edge would be a hard step and every pixel fully on or fully off.
    #[test]
    fn the_edge_is_antialiased() {
        let data = rgba();
        let partial = (0..SIZE)
            .flat_map(|y| (0..SIZE).map(move |x| (x, y)))
            .filter(|&(x, y)| matches!(pixel(&data, x, y)[3], 1..=254))
            .count();
        assert!(partial > 8, "expected soft edges, found {partial} pixels");
    }
}
