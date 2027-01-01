//! The smallest PDF there can be: one page, and on it the image without any loss. It tells nothing about who has made
//! it.

use screenshot_codec::{EncodeError, PngOptions, encode_png};
use screenshot_image::{Image, Pixel};
use zlib_rs::{DeflateConfig, ReturnCode, compress_bound, compress_slice};

use crate::bitmap::DOTS_PER_INCH;
use crate::picture::Picture;
use crate::profile;

/// The units of a page, and how many of them programs accept at most.
const UNITS_PER_INCH: f64 = 72.0;
const LONGEST_SIDE: f64 = 14_400.0;

/// From 1, the fastest, to 9, the smallest.
const EFFORT: u8 = 4;

/// The page is as large as the image is on the screen.
pub fn write(picture: &Picture, scale: f64) -> Result<Vec<u8>, EncodeError> {
    let is_opaque = picture.is_opaque();
    let colors = if is_opaque {
        compressed_colors(&picture.image()?)?
    } else {
        compressed_colors(&straight(picture).ok_or(EncodeError::Failed)?.image()?)?
    };

    let longest = f64::from(picture.width().max(picture.height()));
    let unit = (UNITS_PER_INCH / (DOTS_PER_INCH * scale)).min(LONGEST_SIDE / longest);
    let (wide, high) = (f64::from(picture.width()) * unit, f64::from(picture.height()) * unit);
    let about = format!(
        "/Type /XObject /Subtype /Image /Width {} /Height {} /BitsPerComponent 8 /Filter /FlateDecode",
        picture.width(),
        picture.height()
    );

    let mut document = Document::new();
    document.object("<< /Type /Catalog /Pages 2 0 R >>");
    document.object("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    document.object(&format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {wide:.3} {high:.3}] /Contents 4 0 R \
         /Resources << /XObject << /Image 5 0 R >> >> >>"
    ));
    document.stream("", format!("q {wide:.3} 0 0 {high:.3} 0 0 cm /Image Do Q").as_bytes());
    // The rows are filtered the way of PNG.
    let columns = picture.width();
    let mask = if is_opaque { "" } else { " /SMask 7 0 R" };
    document.stream(
        &format!(
            "{about} /ColorSpace [/ICCBased 6 0 R] \
             /DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns {columns} >>{mask}"
        ),
        &colors,
    );
    document.stream("/N 3 /Alternate /DeviceRGB", &profile::srgb());
    if !is_opaque {
        let opacity: Vec<u8> = picture.pixels().iter().skip(3).step_by(4).copied().collect();
        document.stream(&format!("{about} /ColorSpace /DeviceGray"), &compressed(&opacity)?);
    }
    Ok(document.end())
}

/// The bytes so far, and where each object begins.
struct Document {
    bytes: Vec<u8>,
    places: Vec<usize>,
}

impl Document {
    fn new() -> Self {
        // The second line tells programs that this is no text.
        Self { bytes: b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec(), places: Vec::new() }
    }

    fn write(&mut self, text: &str) {
        self.bytes.extend_from_slice(text.as_bytes());
    }

    fn begin(&mut self) {
        self.places.push(self.bytes.len());
        self.write(&format!("{} 0 obj\n", self.places.len()));
    }

    fn object(&mut self, content: &str) {
        self.begin();
        self.write(content);
        self.write("\nendobj\n");
    }

    fn stream(&mut self, about: &str, data: &[u8]) {
        self.begin();
        self.write(&format!("<< {about} /Length {} >>\nstream\n", data.len()));
        self.bytes.extend_from_slice(data);
        self.write("\nendstream\nendobj\n");
    }

    fn end(mut self) -> Vec<u8> {
        let (table, count) = (self.bytes.len(), self.places.len() + 1);
        self.write(&format!("xref\n0 {count}\n0000000000 65535 f \n"));
        for place in std::mem::take(&mut self.places) {
            self.write(&format!("{place:010} 00000 n \n"));
        }
        self.write(&format!("trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"));
        self.bytes
    }
}

/// The colors as they are before anything shines through them, all of them opaque.
fn straight(picture: &Picture) -> Option<Picture> {
    let straighten = |pixel: &Pixel| {
        let alpha = u32::from(pixel[3]).max(1);
        let [blue, green, red, _] =
            pixel.map(|channel| ((u32::from(channel) * 255 + alpha / 2) / alpha).min(255) as u8);
        [blue, green, red, 255]
    };
    let pixels: Vec<Pixel> = picture.pixels().as_chunks().0.iter().map(straighten).collect();
    Picture::new(picture.width(), picture.height(), pixels.into_flattened())
}

/// What a PNG of an opaque image has in it. A PDF takes that as it is.
fn compressed_colors(image: &Image<'_>) -> Result<Vec<u8>, EncodeError> {
    let png = encode_png(image, None, &PngOptions { color_profile: None, pixels_per_point: 0.0, effort: EFFORT })?;
    let mut colors = Vec::with_capacity(png.len());
    let mut rest = png.get(8..).unwrap_or_default();
    // The length, the name, the data and a checksum.
    while let Some((length, chunk)) = rest.split_first_chunk::<4>() {
        let end = 4 + u32::from_be_bytes(*length) as usize;
        let content = chunk.get(..end).ok_or(EncodeError::Failed)?;
        if let Some(data) = content.strip_prefix(b"IDAT") {
            colors.extend_from_slice(data);
        }
        rest = chunk.get(end + 4..).unwrap_or_default();
    }
    Ok(colors)
}

fn compressed(data: &[u8]) -> Result<Vec<u8>, EncodeError> {
    let mut room = vec![0; compress_bound(data.len())];
    let (compressed, result) = compress_slice(&mut room, data, DeflateConfig::new(EFFORT.into()));
    let length = compressed.len();
    if result != ReturnCode::Ok {
        return Err(EncodeError::Failed);
    }
    room.truncate(length);
    Ok(room)
}

#[cfg(test)]
mod tests {
    use zlib_rs::{InflateConfig, decompress_slice};

    use super::*;

    const WIDTH: u32 = 40;
    const HEIGHT: u32 = 30;

    fn picture(alpha: fn(usize) -> u8) -> Picture {
        let pixel = |index: usize| {
            let (x, y, alpha) = (index % 40, index / 40, alpha(index % 40));
            let color = |value: usize| (value * usize::from(alpha) / 255) as u8;
            [color(x * 5), color(y * 7), color(200), alpha]
        };
        Picture::new(WIDTH, HEIGHT, (0..40 * 30).flat_map(pixel).collect()).unwrap()
    }

    /// The objects, found through the table at the end like every program does it.
    fn objects(pdf: &[u8]) -> Vec<&[u8]> {
        let find = |text: &[u8], from: usize| {
            from + pdf[from..].windows(text.len()).position(|part| part == text).expect("it is there")
        };
        assert!(pdf.starts_with(b"%PDF-1.4\n") && pdf.ends_with(b"%%EOF\n"));
        let tail = String::from_utf8_lossy(&pdf[pdf.len() - 40..]).into_owned();
        let table: usize = tail.split("startxref\n").nth(1).unwrap().lines().next().unwrap().parse().unwrap();
        let text = String::from_utf8(pdf[table..].to_vec()).unwrap();
        let mut lines = text.lines();
        assert_eq!(lines.next(), Some("xref"));
        let count: usize = lines.next().unwrap().strip_prefix("0 ").unwrap().parse().unwrap();
        assert_eq!(lines.next(), Some("0000000000 65535 f "));
        assert!(text.contains(&format!("/Size {count} ")));
        let place = |(index, line): (usize, &str)| {
            assert_eq!(line.len(), 19);
            let place: usize = line[..10].parse().unwrap();
            assert!(pdf[place..].starts_with(format!("{} 0 obj\n", index + 1).as_bytes()));
            &pdf[place..find(b"\nendobj\n", place)]
        };
        lines.take(count - 1).enumerate().map(place).collect()
    }

    fn data(object: &[u8]) -> &[u8] {
        let start = object.windows(8).position(|part| part == b"\nstream\n").unwrap() + 8;
        let data = object[start..].strip_suffix(b"\nendstream").unwrap();
        let about = String::from_utf8_lossy(&object[..start]).into_owned();
        assert!(about.contains(&format!("/Length {} >>", data.len())), "{about}");
        data
    }

    fn unpacked(data: &[u8], length: usize) -> Vec<u8> {
        let mut room = vec![0; length + 100];
        let (bytes, result) = decompress_slice(&mut room, data, InflateConfig::default());
        assert_eq!((result, bytes.len()), (ReturnCode::Ok, length));
        bytes.to_vec()
    }

    #[test]
    fn a_solid_image_is_all_there_is() {
        let pdf = write(&picture(|_| 255), 2.0).unwrap();
        let objects = objects(&pdf);
        assert_eq!(objects.len(), 6);
        let page = String::from_utf8_lossy(objects[2]).into_owned();
        // 192 pixels are an inch.
        assert!(page.contains("/MediaBox [0 0 15.000 11.250]"), "{page}");
        assert_eq!(data(objects[3]), b"q 15.000 0 0 11.250 0 0 cm /Image Do Q");
        // Each row begins with the number of its filter.
        assert_eq!(unpacked(data(objects[4]), 30 * (1 + 40 * 3)).len(), 3630);
        assert_eq!(data(objects[5]), profile::srgb());
        let all = String::from_utf8_lossy(&pdf).into_owned();
        assert!(!all.contains("/SMask") && !all.contains("/Info") && !all.contains("/Metadata"));
    }

    #[test]
    fn what_shines_through_has_a_mask() {
        let fading = |x: usize| (x * 6) as u8;
        let pdf = write(&picture(fading), 1.0).unwrap();
        let objects = objects(&pdf);
        assert_eq!(objects.len(), 7);
        assert!(String::from_utf8_lossy(objects[4]).contains("/SMask 7 0 R"));
        let expected: Vec<u8> = (0..30).flat_map(|_| (0..40).map(fading)).collect();
        assert_eq!(unpacked(data(objects[6]), 40 * 30), expected);
    }

    #[test]
    fn colors_are_what_they_were_without_the_mask() {
        let picture = Picture::new(3, 1, vec![0, 0, 0, 0, 50, 0, 100, 100, 1, 2, 3, 255]).unwrap();
        assert_eq!(straight(&picture).unwrap().pixels(), [0, 0, 0, 255, 128, 0, 255, 255, 1, 2, 3, 255]);
    }

    #[test]
    fn no_page_is_larger_than_programs_accept() {
        let long = Picture::new(32_768, 1, [1, 2, 3, 255].repeat(32_768)).unwrap();
        let pdf = String::from_utf8_lossy(&write(&long, 1.0).unwrap()).into_owned();
        assert!(pdf.contains("/MediaBox [0 0 14400.000 0.439]"));
    }
}
