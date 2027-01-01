//! Writes a compiled resource file (.res), which the linker takes as it is. This needs no tool of the Windows SDK, so the
//! program can be built on any system.

use std::fs;

const NEUTRAL: u16 = 0;
const ENGLISH: u16 = 0x0409;
const ICON: u16 = 3;
const ICON_GROUP: u16 = 14;
const VERSION: u16 = 16;
const MANIFEST: u16 = 24;

/// The numbers under which the program finds its icons.
const ICONS: [(u16, &str); 5] = [
    (1, "Screenshot.ico"),
    (2, "TrayOnDark.ico"),
    (3, "TrayOnLight.ico"),
    (4, "TrayRecording.ico"),
    (5, "TrayPaused.ico"),
];

pub fn compile() -> Vec<u8> {
    // Every such file begins with an empty resource.
    let mut file = resource(0, 0, NEUTRAL, &[]);
    let mut next = 1;
    for (number, name) in ICONS {
        let bytes = fs::read(format!("resources/{name}")).expect("the icons are there");
        icon(&mut file, number, &bytes, &mut next);
    }
    let manifest = fs::read("resources/Screenshot.manifest").expect("the manifest is there");
    file.extend(resource(MANIFEST, 1, NEUTRAL, &manifest));
    file.extend(resource(VERSION, 1, ENGLISH, &version()));
    file
}

fn resource(kind: u16, name: u16, language: u16, data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(32 + data.len() + 3);
    bytes.extend((data.len() as u32).to_le_bytes());
    bytes.extend(32_u32.to_le_bytes());
    // Numbers instead of names.
    for value in [0xFFFF, kind, 0xFFFF, name] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend(0_u32.to_le_bytes());
    // Movable and shared, as everything has been since Windows 95.
    let flags: u16 = if kind == 0 { 0 } else { 0x1030 };
    bytes.extend(flags.to_le_bytes());
    bytes.extend(language.to_le_bytes());
    bytes.extend([0; 8]);
    bytes.extend(data);
    pad(&mut bytes);
    bytes
}

fn pad(bytes: &mut Vec<u8>) {
    bytes.resize(bytes.len().next_multiple_of(4), 0);
}

/// Each picture becomes a resource of its own, and the group says which of them belong together.
fn icon(file: &mut Vec<u8>, number: u16, bytes: &[u8], next: &mut u16) {
    let count = u16::from_le_bytes([bytes[4], bytes[5]]);
    let mut group = bytes[..6].to_vec();
    for entry in bytes[6..].chunks_exact(16).take(count.into()) {
        let value = |at: usize| u32::from_le_bytes([entry[at], entry[at + 1], entry[at + 2], entry[at + 3]]) as usize;
        let (length, offset) = (value(8), value(12));
        file.extend(resource(ICON, *next, NEUTRAL, &bytes[offset..offset + length]));
        group.extend(&entry[..12]);
        group.extend(next.to_le_bytes());
        *next += 1;
    }
    file.extend(resource(ICON_GROUP, number, NEUTRAL, &group));
}

/// What the Explorer shows in the properties of the file.
fn version() -> Vec<u8> {
    let version = std::fs::read_to_string("../../VERSION").expect("the file VERSION is there").trim().to_owned();
    let mut parts = version.split('.').map(|part| part.parse::<u32>().expect("a number"));
    let mut part = || parts.next().unwrap_or(0);
    let (high, low) = (part() << 16 | part(), part() << 16);

    let mut fixed = Vec::new();
    // Signature, layout, version of the file and of the product, mask and flags, Windows, program, and no date.
    for value in [0xFEEF_04BD, 0x0001_0000, high, low, high, low, 0x3F, 0, 0x0004_0004, 1, 0, 0, 0] {
        fixed.extend(value.to_le_bytes());
    }
    let texts = [
        ("CompanyName", "zoefix"),
        ("FileDescription", "Screenshot"),
        ("FileVersion", &version),
        ("InternalName", "Screenshot"),
        ("LegalCopyright", "MIT License"),
        ("OriginalFilename", "Screenshot.exe"),
        ("ProductName", "Screenshot"),
        ("ProductVersion", &version),
    ];
    let texts: Vec<Vec<u8>> = texts.iter().map(|(name, text)| block(name, Value::Text(text), &[])).collect();
    // English, in Unicode.
    let table = block("040904b0", Value::None, &texts);
    let translation = [ENGLISH.to_le_bytes(), 1200_u16.to_le_bytes()].concat();
    let translation = block("Translation", Value::Bytes(&translation), &[]);
    let children = [block("StringFileInfo", Value::None, &[table]), block("VarFileInfo", Value::None, &[translation])];
    block("VS_VERSION_INFO", Value::Bytes(&fixed), &children)
}

enum Value<'a> {
    None,
    Text(&'a str),
    Bytes(&'a [u8]),
}

/// A name, a value and further blocks, each of which begins at a multiple of four bytes.
fn block(name: &str, value: Value<'_>, children: &[Vec<u8>]) -> Vec<u8> {
    let wide = |text: &str| -> Vec<u8> { text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() };
    let (length, is_text, value) = match value {
        Value::None => (0, true, Vec::new()),
        // The length of a text is in characters.
        Value::Text(text) => (text.encode_utf16().count() + 1, true, wide(text)),
        Value::Bytes(bytes) => (bytes.len(), false, bytes.to_vec()),
    };
    let mut bytes = vec![0; 2];
    bytes.extend((length as u16).to_le_bytes());
    bytes.extend(u16::from(is_text).to_le_bytes());
    bytes.extend(wide(name));
    pad(&mut bytes);
    bytes.extend(value);
    for child in children {
        pad(&mut bytes);
        bytes.extend(child);
    }
    let size = bytes.len() as u16;
    bytes[..2].copy_from_slice(&size.to_le_bytes());
    bytes
}
