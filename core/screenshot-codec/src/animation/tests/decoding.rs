//! What a viewer shows, according to decoders that have nothing to do with the encoders here.

use std::io::Cursor;
use std::{mem, ptr, slice};

use libwebp_sys as libwebp;
use screenshot_image::Pixel;

use crate::animation::AnimationFormat;

/// A state of the screen, in the channels of the pictures but not premultiplied.
pub(super) struct Shown {
    pub pixels: Vec<Pixel>,
    pub milliseconds: u64,
}

pub(super) fn decode(format: AnimationFormat, file: &[u8]) -> Vec<Shown> {
    let shown = match format {
        AnimationFormat::Gif => decode_gif(file),
        AnimationFormat::Webp => decode_webp(file),
        AnimationFormat::Apng => decode_apng(file),
    };
    let least = if format == AnimationFormat::Gif { 20 } else { 11 };
    assert!(shown.iter().all(|shown| shown.milliseconds >= least), "browsers would show this for a tenth of a second");
    shown
}

/// Lays pixels, which are red, green, blue and alpha, on a part of the canvas.
fn lay(canvas: &mut [Pixel], width: usize, [x, y, columns, rows]: [usize; 4], pixels: &[Pixel], replaces: bool) {
    assert!(x + columns <= width && (y + rows) * width <= canvas.len(), "inside of the canvas");
    assert_eq!(pixels.len(), columns * rows);
    for (row, new) in canvas.chunks_exact_mut(width).skip(y).zip(pixels.chunks_exact(columns)) {
        for (old, new) in row[x..x + columns].iter_mut().zip(new) {
            let [red, green, blue, alpha] = *new;
            assert!(replaces || alpha == 0 || alpha == u8::MAX, "nothing is mixed");
            if replaces || alpha > 0 {
                *old = [blue, green, red, alpha];
            }
        }
    }
}

fn decode_gif(file: &[u8]) -> Vec<Shown> {
    let mut options = ::gif::DecodeOptions::new();
    options.set_color_output(::gif::ColorOutput::RGBA);
    options.check_frame_consistency(true);
    // Its check for end codes also complains about those in a block of their own. The tests of the compression have it.
    let mut decoder = options.read_info(file).unwrap();
    assert_eq!(decoder.repeat(), ::gif::Repeat::Infinite);
    let (width, height) = (usize::from(decoder.width()), usize::from(decoder.height()));

    let mut canvas = vec![[0; 4]; width * height];
    let mut shown = Vec::new();
    while let Some(frame) = decoder.read_next_frame().unwrap() {
        let area = [frame.left, frame.top, frame.width, frame.height].map(usize::from);
        lay(&mut canvas, width, area, frame.buffer.as_chunks::<4>().0, false);
        shown.push(Shown { pixels: canvas.clone(), milliseconds: u64::from(frame.delay) * 10 });
        if frame.dispose == ::gif::DisposalMethod::Background {
            let nothing = vec![[0; 4]; area[2] * area[3]];
            lay(&mut canvas, width, area, &nothing, true);
        }
    }
    shown
}

fn decode_apng(file: &[u8]) -> Vec<Shown> {
    let mut decoder = ::png::Decoder::new(Cursor::new(file));
    decoder.ignore_checksums(false);
    let mut reader = decoder.read_info().unwrap();
    let (width, height) = (reader.info().width as usize, reader.info().height as usize);
    let animation = *reader.info().animation_control().unwrap();
    assert_eq!(animation.num_plays, 0);

    let mut canvas = vec![[0; 4]; width * height];
    let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
    let mut shown = Vec::new();
    for _ in 0..animation.num_frames {
        let output = reader.next_frame(&mut buffer).unwrap();
        let frame = *reader.info().frame_control().unwrap();
        let area = [frame.x_offset, frame.y_offset, frame.width, frame.height].map(|value| value as usize);
        let bytes = &buffer[..output.buffer_size()];
        let pixels: Vec<Pixel> = match output.color_type {
            ::png::ColorType::Rgba => bytes.as_chunks::<4>().0.to_vec(),
            ::png::ColorType::Rgb => bytes.as_chunks::<3>().0.iter().map(|[r, g, b]| [*r, *g, *b, 255]).collect(),
            other => panic!("{other:?}"),
        };
        lay(&mut canvas, width, area, &pixels, frame.blend_op == ::png::BlendOp::Source);
        assert_eq!(frame.dispose_op, ::png::DisposeOp::None);
        let milliseconds = u64::from(frame.delay_num) * 1000 / u64::from(frame.delay_den);
        shown.push(Shown { pixels: canvas.clone(), milliseconds });
    }
    reader.finish().unwrap();
    shown
}

fn decode_webp(file: &[u8]) -> Vec<Shown> {
    let data = libwebp::WebPData { bytes: file.as_ptr(), size: file.len() };
    let mut shown = Vec::new();
    // SAFETY: the data leads to the file, which stays until the end. All other pointers lead to values of this
    // function, zeros are valid options, and libwebp lends a whole canvas for each frame until the next one.
    unsafe {
        let mut options: libwebp::WebPAnimDecoderOptions = mem::zeroed();
        assert_ne!(libwebp::WebPAnimDecoderOptionsInit(&mut options), 0);
        options.color_mode = libwebp::WEBP_CSP_MODE::MODE_BGRA;
        let decoder = libwebp::WebPAnimDecoderNew(&data, &options);
        assert!(!decoder.is_null());
        let mut info = libwebp::WebPAnimInfo::default();
        assert_ne!(libwebp::WebPAnimDecoderGetInfo(decoder, &mut info), 0);
        assert_eq!(info.loop_count, 0);
        let size = (info.canvas_width * info.canvas_height) as usize;
        let mut end = 0;
        while libwebp::WebPAnimDecoderHasMoreFrames(decoder) != 0 {
            let (mut pixels, mut timestamp) = (ptr::null_mut(), 0);
            assert_ne!(libwebp::WebPAnimDecoderGetNext(decoder, &mut pixels, &mut timestamp), 0);
            let pixels = slice::from_raw_parts(pixels.cast::<Pixel>(), size).to_vec();
            shown.push(Shown { pixels, milliseconds: (timestamp - end) as u64 });
            end = timestamp;
        }
        libwebp::WebPAnimDecoderDelete(decoder);
        assert_eq!(shown.len(), info.frame_count as usize);
    }
    shown
}
