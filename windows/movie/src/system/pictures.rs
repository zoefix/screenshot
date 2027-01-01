//! The pictures of a movie, one after the other, each in a texture of its own.
//!
//! Decoders make them in the colors of video. The system could turn those into the ones of the screen, but it does not know
//! which they are, and for small movies it guesses wrong.

use std::path::{Path, PathBuf};
use std::{ptr, slice};

use screenshot_media::{At, Developer, Graphics, Nv12, develop};
use windows::Win32::Graphics::Direct3D11::{D3D11_TEXTURE2D_DESC, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_NV12;
use windows::Win32::Media::MediaFoundation::{
    IMF2DBuffer, IMFAttributes, IMFDXGIBuffer, IMFMediaBuffer, IMFMediaType, IMFSample, MF_MT_DEFAULT_STRIDE,
    MF_MT_FRAME_SIZE, MF_MT_MINIMUM_DISPLAY_APERTURE, MF_SOURCE_READER_D3D_MANAGER, MFCreateAttributes,
    MFMediaType_Video, MFVideoFormat_NV12,
};
use windows::core::Interface;

use super::shelf::{Picture, Shelf};
use super::stream::{PICTURES, Piece, Stream, kind, pair};
use crate::shape::Area;
use crate::trouble::Trouble;

pub struct Pictures {
    source: PathBuf,
    graphics: Graphics,
    stream: Stream,
    /// What somebody wants to see of the movie.
    part: Area,
    form: Form,
    /// For pictures on the graphics card, with the size of the textures that it takes.
    developer: Option<((u32, u32), Developer)>,
    shelf: Shelf,
    /// Where they begin.
    start: i64,
    /// The graphics card says that it can do it, but it has not shown a picture yet.
    is_doubtful: bool,
}

/// How the pictures come. They may be larger than the movie, because decoders work in blocks.
#[derive(Debug, Clone, Copy)]
struct Form {
    size: (u32, u32),
    /// Where the movie begins in them.
    start: (u32, u32),
    /// Bytes from one row to the next, for memory that does not say so itself.
    stride: usize,
}

impl Pictures {
    /// `part` is what is wanted of each picture, and lies within the movie.
    pub fn open(source: &Path, part: Area, graphics: &Graphics) -> Result<Self, Trouble> {
        // The processor takes longer, but it can decode everything that the system knows.
        if !graphics.is_software()
            && let Ok(pictures) = Self::with(source, part, graphics, true)
        {
            return Ok(pictures);
        }
        Self::with(source, part, graphics, false)
    }

    fn with(source: &Path, part: Area, graphics: &Graphics, is_on_card: bool) -> Result<Self, Trouble> {
        let attributes = attributes(is_on_card.then_some(graphics))?;
        let stream = Stream::open(source, PICTURES, Some(&attributes))?;
        stream.convert(&kind(&MFMediaType_Video, &MFVideoFormat_NV12)?)?;
        let form = Form::of(&stream.form()?)?;
        Ok(Self {
            source: source.to_owned(),
            graphics: graphics.clone(),
            stream,
            part,
            form,
            developer: None,
            shelf: Shelf::default(),
            start: 0,
            is_doubtful: is_on_card,
        })
    }

    /// Goes on with the last picture before this time that stands for itself.
    pub fn seek(&mut self, time: i64) -> Result<(), Trouble> {
        self.start = time;
        self.stream.seek(time)
    }

    /// Nothing at the end.
    pub fn next(&mut self) -> Result<Option<(Picture, i64)>, Trouble> {
        let mut next = self.take();
        if next.is_err() && self.is_doubtful {
            let start = self.start;
            *self = Self::with(&self.source, self.part, &self.graphics, false)?;
            if start > 0 {
                self.seek(start)?;
            }
            next = self.take();
        }
        self.is_doubtful = false;
        next
    }

    fn take(&mut self) -> Result<Option<(Picture, i64)>, Trouble> {
        let Some(Piece { sample, time, is_different }) = self.stream.next()? else { return Ok(None) };
        if is_different {
            self.form = Form::of(&self.stream.form()?)?;
        }
        let picture = self.shelf.take(&self.graphics, self.part.size())?;
        self.copy(&sample, &picture.texture)?;
        Ok(Some((picture, time)))
    }

    /// Takes what is wanted out of what the decoder has made, so that the decoder gets its memory back at once.
    fn copy(&mut self, sample: &IMFSample, target: &ID3D11Texture2D) -> Result<(), Trouble> {
        let Form { size, start, .. } = self.form;
        let part = Area { left: start.0 + self.part.left, top: start.1 + self.part.top, ..self.part };
        if part.left + part.width > size.0 || part.top + part.height > size.1 {
            return Err(Trouble::new("a picture of the movie is smaller than it should be"));
        }
        // SAFETY: Only looks for the buffer, of which there is one for each picture.
        let buffer = unsafe { sample.GetBufferByIndex(0) }.at("take a picture of the movie")?;
        match buffer.cast::<IMFDXGIBuffer>() {
            Ok(buffer) => self.copy_texture(&buffer, part, target),
            Err(_) => self.copy_memory(&buffer, part, target),
        }
    }

    fn copy_texture(&mut self, buffer: &IMFDXGIBuffer, part: Area, target: &ID3D11Texture2D) -> Result<(), Trouble> {
        let step = "take a picture from the graphics card";
        let (mut raw, mut description) = (ptr::null_mut(), D3D11_TEXTURE2D_DESC::default());
        // SAFETY: The buffer hands out a texture of the device that the reader has, and it is released at the end.
        let (source, layer) = unsafe {
            buffer.GetResource(&ID3D11Texture2D::IID, &mut raw).at(step)?;
            let source = ID3D11Texture2D::from_raw(raw);
            source.GetDesc(&mut description);
            (source, buffer.GetSubresourceIndex().at(step)?)
        };
        let size = (description.Width, description.Height);
        if description.Format != DXGI_FORMAT_NV12 || part.left + part.width > size.0 || part.top + part.height > size.1
        {
            return Err(Trouble::new("the pictures on the graphics card have another form"));
        }
        if self.developer.as_ref().is_none_or(|(known, _)| *known != size) {
            self.developer = Some((size, Developer::new(&self.graphics, size, part.size())?));
        }
        let Some((_, developer)) = &mut self.developer else { return Ok(()) };
        Ok(developer.develop((&source, layer), area(part), target)?)
    }

    fn copy_memory(&self, buffer: &IMFMediaBuffer, part: Area, target: &ID3D11Texture2D) -> Result<(), Trouble> {
        let step = "take a picture from memory";
        // The rows with the colors follow those with the brightness, and there are half as many.
        let rows = self.form.size.1 as usize;
        let length = |stride: usize| stride * (rows + rows.div_ceil(2));
        let (mut first, mut pixels) = (ptr::null_mut(), None);
        if let Ok(plane) = buffer.cast::<IMF2DBuffer>() {
            let mut stride = 0;
            // SAFETY: Between locking and unlocking the memory belongs to nobody else, and it has all rows.
            unsafe {
                plane.Lock2D(&mut first, &mut stride).at(step)?;
                if let Ok(stride) = usize::try_from(stride) {
                    let bytes = slice::from_raw_parts(first, length(stride));
                    pixels = develop(&Nv12 { bytes, stride, rows }, area(part));
                }
                plane.Unlock2D().at(step)?;
            }
        } else {
            let (mut filled, stride) = (0, self.form.stride);
            // SAFETY: As above, and nothing beyond what is filled is read.
            unsafe {
                buffer.Lock(&mut first, None, Some(&mut filled)).at(step)?;
                let bytes = slice::from_raw_parts(first, filled as usize);
                pixels = develop(&Nv12 { bytes, stride, rows }, area(part));
                buffer.Unlock().at(step)?;
            }
        }
        let pixels = pixels.ok_or_else(|| Trouble::new("a picture of the movie is not complete"))?;
        let _locked = self.graphics.lock();
        // SAFETY: There are as many pixels as the texture has.
        unsafe { self.graphics.context.UpdateSubresource(target, 0, None, pixels.as_ptr().cast(), part.width * 4, 0) };
        Ok(())
    }
}

fn area(part: Area) -> screenshot_media::Area {
    let Area { left, top, width, height } = part;
    screenshot_media::Area { left, top, width, height }
}

impl Form {
    fn of(kind: &IMFMediaType) -> Result<Self, Trouble> {
        let size =
            pair(kind, &MF_MT_FRAME_SIZE).ok_or_else(|| Trouble::new("nobody knows the size of the pictures"))?;
        // `MFVideoArea`: for both directions a fraction and a whole number, and then the size.
        let mut area = [0; 16];
        // SAFETY: Fails when there is no such area, and then there are zeros.
        let _ = unsafe { kind.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut area, None) };
        let start = |at: usize| u32::try_from(i16::from_le_bytes([area[at], area[at + 1]])).unwrap_or(0);
        // SAFETY: Only reads a number.
        let stride = unsafe { kind.GetUINT32(&MF_MT_DEFAULT_STRIDE) };
        let stride = stride.map_or(size.0, |stride| stride.max(size.0)) as usize;
        Ok(Self { size, start: (start(2), start(6)), stride })
    }
}

/// The decoder works on the graphics card if there is one.
fn attributes(graphics: Option<&Graphics>) -> Result<IMFAttributes, Trouble> {
    let step = "describe how the movie is read";
    let mut attributes = None;
    // SAFETY: The object is new, and the manager lives as long as the reader needs it.
    unsafe {
        MFCreateAttributes(&mut attributes, 2).at(step)?;
        let attributes = attributes.ok_or_else(|| Trouble::new("there are no attributes"))?;
        if let Some(graphics) = graphics {
            attributes.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &graphics.manager).at(step)?;
        }
        Ok(attributes)
    }
}
