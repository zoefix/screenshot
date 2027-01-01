//! From a picture of the screen to one that encoders take.

use windows::Win32::Graphics::Direct3D11::{D3D11_BIND_RENDER_TARGET, D3D11_BOX, ID3D11DeviceContext, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_NV12;

use super::processor::{Colors, Processor};
use super::{Graphics, Picture, about};
use crate::failure::{At, Failure, Outcome};
use crate::fitting::{Area, fitted};
use crate::planes::{Pixels, Planes};
use crate::video::write;

/// How the encoder gets its pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// Everything stays on the graphics card.
    Card,
    /// For encoders that run on the processor, or on another card.
    Memory,
}

#[derive(Debug)]
pub struct Converter {
    graphics: Graphics,
    /// The size of the pictures that fill the movie.
    usual: (u32, u32),
    movie: (u32, u32),
    rate: u32,
    means: Means,
}

#[derive(Debug)]
enum Means {
    Card(Card),
    /// The graphics card does the work, and the result goes into memory.
    Reading {
        card: Card,
        canvas: ID3D11Texture2D,
        copy: ID3D11Texture2D,
    },
    /// There is no graphics card. This is for pictures of a single size.
    Processor(Option<(Planes, ID3D11Texture2D)>),
}

/// The video processor, and the largest pictures it was set up for.
#[derive(Debug)]
struct Card {
    processor: Processor,
    largest: (u32, u32),
}

impl Converter {
    pub fn new(graphics: &Graphics, route: Route, usual: (u32, u32), movie: (u32, u32), rate: u32) -> Outcome<Self> {
        let card = || Card::new(graphics, usual, movie, rate);
        let means = match route {
            Route::Card => Means::Card(card()?),
            Route::Memory if graphics.is_software() => Means::Processor(None),
            Route::Memory => Means::Reading {
                card: card()?,
                canvas: graphics.texture(movie, DXGI_FORMAT_NV12, D3D11_BIND_RENDER_TARGET)?,
                copy: graphics.readable_texture(movie, DXGI_FORMAT_NV12)?,
            },
        };
        Ok(Self { graphics: graphics.clone(), usual, movie, rate, means })
    }

    /// Only `part` of the picture counts. If that does not have the usual size, it lies in the middle of the movie.
    pub fn convert(&mut self, picture: &ID3D11Texture2D, part: Area, target: &Picture) -> Outcome<()> {
        let step = "convert a picture";
        let description = about(picture);
        let part = part.within((description.Width, description.Height)).at(step)?;
        let place = fitted(part.size(), self.usual, self.movie);
        match (&mut self.means, target) {
            (Means::Card(card), Picture::Texture(target)) => {
                card.make_room(&self.graphics, part, self.movie, self.rate)?;
                card.processor.convert((picture, part), (target, place))
            }
            (Means::Reading { card, canvas, copy }, Picture::Memory(target)) => {
                card.make_room(&self.graphics, part, self.movie, self.rate)?;
                card.processor.convert((picture, part), (&*canvas, place))?;
                // SAFETY: Both textures have the same size and format.
                unsafe { self.graphics.context.CopyResource(&*copy, &*canvas) };
                let (width, length) = (self.movie.0 as usize, Planes::length(self.movie));
                // The colors follow right behind the brightness, in rows that are as far apart.
                self.graphics.read(copy, self.movie.1 / 2 * 3, |rows, pitch| {
                    write(target, length, |bytes| {
                        for (row, line) in bytes.chunks_exact_mut(width).zip(rows.chunks(pitch)) {
                            row.copy_from_slice(&line[..width]);
                        }
                        Ok(())
                    })
                })?
            }
            (Means::Processor(ready), Picture::Memory(target)) => {
                let is_ready = ready.as_ref().is_some_and(|(_, copy)| {
                    let known = about(copy);
                    (known.Width, known.Height, known.Format) == (part.width, part.height, description.Format)
                });
                if !is_ready {
                    let copy = self.graphics.readable_texture(part.size(), description.Format)?;
                    *ready = Some((Planes::new(part.size(), self.movie, place), copy));
                }
                let (planes, copy) = ready.as_mut().at(step)?;
                copy_part(&self.graphics.context, picture, part, copy);
                self.graphics.read(copy, part.height, |rows, stride| {
                    let source = Pixels { bytes: rows, stride, size: part.size() };
                    write(target, Planes::length(self.movie), |bytes| {
                        planes.convert(&source, bytes);
                        Ok(())
                    })
                })?
            }
            _ => Err(Failure::new(step, "it has to go somewhere else")),
        }
    }
}

impl Card {
    fn new(graphics: &Graphics, largest: (u32, u32), movie: (u32, u32), rate: u32) -> Outcome<Self> {
        Ok(Self {
            processor: Processor::new(graphics, largest, movie, rate, (Colors::Screen, Colors::Video))?,
            largest,
        })
    }

    /// A window may have become larger than it was. For smaller ones everything can stay.
    fn make_room(&mut self, graphics: &Graphics, part: Area, movie: (u32, u32), rate: u32) -> Outcome<()> {
        let largest = (self.largest.0.max(part.width), self.largest.1.max(part.height));
        if largest != self.largest {
            *self = Self::new(graphics, largest, movie, rate)?;
        }
        Ok(())
    }
}

/// Copies a part of a picture into a texture of its size.
pub fn copy_part(context: &ID3D11DeviceContext, picture: &ID3D11Texture2D, part: Area, target: &ID3D11Texture2D) {
    let Area { left, top, width, height } = part;
    let area = D3D11_BOX { left, top, front: 0, right: left + width, bottom: top + height, back: 1 };
    // SAFETY: The part lies within the picture, and the target has its format.
    unsafe { context.CopySubresourceRegion(target, 0, 0, 0, 0, picture, 0, Some(&area)) };
}
