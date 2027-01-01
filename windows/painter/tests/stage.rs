//! What is on the screen while somebody draws has to be what the finished image shows. So every document is painted in both
//! ways: at once into a picture, and step by step, only where something has changed.

#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};

use screenshot_model::MarkDocument;
use screenshot_painter::{Easel, Ground, Picture, Region, Stage, View};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
    D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext,
    ID3D11Texture2D,
};

const WIDTH: usize = 480;
const HEIGHT: usize = 320;
const SCALE: f64 = 2.0;
const VIEW: View = View { origin: (0.0, 0.0), scale: SCALE };

struct Page(Picture);

impl Ground for Page {
    fn part(&self, region: Region) -> Option<Picture> {
        Some(self.0.part(region))
    }
}

fn page() -> Picture {
    let pixel = |index: usize| {
        let (x, y) = (index % WIDTH, index / WIDTH);
        let is_ink = y / 12 % 2 == 1 && (x / 4 * 37 + y / 12 * 11) % 7 < 5;
        if is_ink { [56, 44, 40, 255] } else { [250, 240 - (y * 50 / HEIGHT) as u8, 235 - (x * 60 / WIDTH) as u8, 255] }
    };
    Picture::new(WIDTH, HEIGHT, (0..WIDTH * HEIGHT).flat_map(pixel).collect()).unwrap()
}

fn device() -> (ID3D11Device, ID3D11DeviceContext) {
    let (mut device, mut context) = (None, None);
    let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
    // SAFETY: Both places are valid during the call.
    unsafe {
        let (kind, version) = (D3D_DRIVER_TYPE_WARP, D3D11_SDK_VERSION);
        let (device, context) = (Some(&raw mut device), Some(&raw mut context));
        D3D11CreateDevice(None, kind, HMODULE::default(), flags, None, version, device, None, context).unwrap();
    }
    (device.unwrap(), context.unwrap())
}

/// The top left corner of a texture.
fn read(device: &ID3D11Device, context: &ID3D11DeviceContext, texture: &ID3D11Texture2D, region: &Region) -> Picture {
    let mut description = D3D11_TEXTURE2D_DESC::default();
    // SAFETY: The memory is read only while it is mapped, and no further than it reaches.
    unsafe {
        texture.GetDesc(&mut description);
        description.Usage = D3D11_USAGE_STAGING;
        description.BindFlags = 0;
        description.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let mut copy = None;
        device.CreateTexture2D(&description, None, Some(&mut copy)).unwrap();
        let copy = copy.unwrap();
        context.CopyResource(&copy, texture);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        context.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).unwrap();
        let mut pixels = Vec::new();
        for row in 0..region.height {
            let line = mapped.pData.cast::<u8>().add(row * mapped.RowPitch as usize);
            pixels.extend_from_slice(std::slice::from_raw_parts(line, region.width * 4));
        }
        context.Unmap(&copy, 0);
        Picture::new(region.width, region.height, pixels).unwrap()
    }
}

/// `MARKS_FIXTURES` is for a test that runs on another computer than the one that has compiled it.
fn documents() -> Vec<(String, MarkDocument)> {
    let here = || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/fixtures/marks");
    let folder = std::env::var_os("MARKS_FIXTURES").map_or_else(here, PathBuf::from);
    let mut files: Vec<PathBuf> = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()).collect();
    files.retain(|file| file.extension().is_some_and(|extension| extension == "json"));
    files.sort();
    let name = |file: &Path| file.file_stem().unwrap().to_string_lossy().into_owned();
    files
        .iter()
        .map(|file| (name(file), MarkDocument::from_json(&fs::read_to_string(file).unwrap()).unwrap()))
        .collect()
}

#[test]
fn the_screen_shows_what_the_image_will() {
    let (device, context) = device();
    let easel = Easel::on(&device).unwrap();
    let documents = documents();
    assert!(!documents.is_empty());
    for (name, mut document) in documents {
        let mut finished = page();
        easel.flatten(&mut document, &mut finished, VIEW.origin, SCALE).unwrap();

        // The marks come one after the other, and every step only paints what it has changed.
        let ground = Page(page());
        let mut stage = Stage::new((WIDTH, HEIGHT), VIEW);
        let mut shown = page();
        let ids: Vec<u64> = document.marks().iter().map(|mark| mark.id).collect();
        for count in 0..=ids.len() {
            let mut part = MarkDocument::from_json(&document.to_json()).unwrap();
            ids[count..].iter().for_each(|&id| part.delete(id));
            for region in stage.update(&mut part, None, &ground) {
                let sheet = easel.sheet(&device, (region.width as u32, region.height as u32)).unwrap();
                let below = ground.part(region).unwrap();
                let all = D3D11_BOX {
                    left: 0,
                    top: 0,
                    front: 0,
                    right: region.width as u32,
                    bottom: region.height as u32,
                    back: 1,
                };
                let row = region.width as u32 * 4;
                // SAFETY: There are as many bytes as the box asks for.
                unsafe {
                    context.UpdateSubresource(&sheet.texture, 0, Some(&all), below.pixels.as_ptr().cast(), row, 0);
                }
                let (view, area) = (stage.view(&region), stage.area(&region));
                easel
                    .paint_on(&sheet, sheet.size, |context| stage.paint(&easel, context, &mut part, view, &area))
                    .unwrap();
                let painted = read(&device, &context, &sheet.texture, &region);
                for y in 0..region.height {
                    let (to, from) = (((region.top + y) * WIDTH + region.left) * 4, y * region.width * 4);
                    shown.pixels[to..to + region.width * 4]
                        .copy_from_slice(&painted.pixels[from..from + region.width * 4]);
                }
            }
        }
        let worst = shown.pixels.iter().zip(&finished.pixels).map(|(one, other)| one.abs_diff(*other)).max();
        let off = shown.pixels.iter().zip(&finished.pixels).filter(|(one, other)| one.abs_diff(**other) > 2).count();
        println!("{name}: {off} values are off by more than 2, the worst one by {worst:?}");
        assert!(off * 2000 < shown.pixels.len(), "{name}: {off} values are not what they should be");
    }
}

#[test]
fn only_what_has_changed_is_painted_again() {
    let (_, mut document) = documents().swap_remove(0);
    let ground = Page(page());
    let mut stage = Stage::new((WIDTH, HEIGHT), VIEW);
    assert!(!stage.update(&mut document, None, &ground).is_empty());
    assert_eq!(stage.update(&mut document, None, &ground), []);
}
