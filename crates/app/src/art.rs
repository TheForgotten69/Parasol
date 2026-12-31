//! A game's pictures cut small, for a list that shows many at once.

use gpui::{App, Asset, ImageCacheError, Img, RenderImage, img};
use image::imageops::FilterType;
use image::{DynamicImage, Frame};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Kept in memory cut to size: Steam's wide picture takes 5 MB whole, and a strip of it 0.25.
enum Cut {}

#[derive(Clone, Hash)]
struct Wanted {
    file: PathBuf,
    size: (u32, u32),
}

impl Asset for Cut {
    type Source = Wanted;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    #[expect(
        clippy::manual_async_fn,
        reason = "an async one would hold the App, and this may not"
    )]
    fn load(wanted: Wanted, _: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        async move {
            let bytes = std::fs::read(&wanted.file)?;
            let whole = image::load_from_memory(&bytes)?;
            Ok(Arc::new(RenderImage::new([cut(&whole, wanted.size)])))
        }
    }
}

/// The middle of a picture in this shape and size.
fn cut(whole: &DynamicImage, (width, height): (u32, u32)) -> Frame {
    let small = whole.resize_to_fill(width, height, FilterType::Triangle);
    let mut small = small.into_rgba8();
    // gpui draws blue first.
    for pixel in small.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Frame::new(small)
}

/// The middle of the picture in `file`, `size` pixels wide and high.
pub fn small(file: &Path, size: (u32, u32)) -> Img {
    let wanted = Wanted {
        file: file.into(),
        size,
    };
    img(move |window: &mut gpui::Window, cx: &mut App| window.use_asset::<Cut>(&wanted, cx))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn a_strip_is_the_middle_of_a_picture_with_blue_first() {
        let red = |_, y| match y {
            40..60 => Rgba([200, 10, 20, 255]),
            _ => Rgba([0, 0, 0, 255]),
        };
        let whole = DynamicImage::ImageRgba8(RgbaImage::from_fn(100, 100, red));
        let strip = cut(&whole, (50, 5)).into_buffer();
        assert_eq!(strip.dimensions(), (50, 5));
        assert_eq!(strip.get_pixel(25, 2).0, [20, 10, 200, 255]);
    }
}
