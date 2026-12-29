use screenshot_image::Pixel;

/// Undoes the premultiplication. The order of the channels stays.
pub(crate) fn straighten(pixel: Pixel) -> Pixel {
    let alpha = pixel[3];
    if alpha == u8::MAX {
        return pixel;
    }
    if alpha == 0 {
        return [0; 4];
    }
    let divide = |channel: u8| {
        let alpha = u32::from(alpha);
        ((u32::from(channel) * 255 + alpha / 2) / alpha).min(255) as u8
    };
    [divide(pixel[0]), divide(pixel[1]), divide(pixel[2]), alpha]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn divides_with_exact_rounding() {
        for alpha in 1..=u8::MAX {
            for channel in 0..=alpha {
                let exact = (f64::from(channel) * 255.0 / f64::from(alpha)).round() as u8;
                assert_eq!(straighten([channel, 0, alpha, alpha]), [exact, 0, 255, alpha]);
            }
        }
    }

    #[test]
    fn survives_colors_that_were_never_premultiplied() {
        assert_eq!(straighten([255, 255, 255, 0]), [0; 4]);
        assert_eq!(straighten([200, 10, 0, 100]), [255, 26, 0, 100]);
    }
}
