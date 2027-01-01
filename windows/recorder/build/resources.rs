//! Writes a compiled resource file (.res), which the linker takes as it is, so that no tool of the Windows SDK is
//! needed.

const NEUTRAL: u16 = 0;
const ENGLISH: u16 = 0x0409;
const VERSION: u16 = 16;
const MANIFEST: u16 = 24;

/// Says that no administrator is needed, that the program knows the Windows it runs on, and that it counts in the
/// pixels of each display.
const RIGHTS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="io.github.zoefix.screenshot.recorder" version="1.0.0.0"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
      <heapType xmlns="http://schemas.microsoft.com/SMI/2020/WindowsSettings">SegmentHeap</heapType>
    </windowsSettings>
  </application>
</assembly>
"#;

pub fn compile(version: &str) -> Vec<u8> {
    // Every such file begins with an empty resource.
    let mut file = resource(0, 0, NEUTRAL, &[]);
    file.extend(resource(MANIFEST, 1, NEUTRAL, RIGHTS.as_bytes()));
    file.extend(resource(VERSION, 1, ENGLISH, &describe(version)));
    file
}

fn resource(kind: u16, name: u16, language: u16, data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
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

/// What the Explorer shows in the properties of the file, and the Task Manager as the name of the process.
fn describe(version: &str) -> Vec<u8> {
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
        ("FileVersion", version),
        ("InternalName", "screenshot-recorder"),
        ("LegalCopyright", "MIT License"),
        ("OriginalFilename", "screenshot-recorder.exe"),
        ("ProductName", "Screenshot"),
        ("ProductVersion", version),
    ];
    let texts: Vec<u8> = blocks(texts.iter().map(|(name, text)| block(name, true, &wide(text), &[])));
    let table = block("StringFileInfo", true, &[], &block("040904b0", true, &[], &texts));
    // English, in Unicode.
    let translation = [ENGLISH.to_le_bytes(), 1200_u16.to_le_bytes()].concat();
    let translation = block("VarFileInfo", true, &[], &block("Translation", false, &translation, &[]));
    block("VS_VERSION_INFO", false, &fixed, &blocks([table, translation].into_iter()))
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// Each one begins at a multiple of four bytes.
fn blocks(all: impl Iterator<Item = Vec<u8>>) -> Vec<u8> {
    all.fold(Vec::new(), |mut bytes, block| {
        pad(&mut bytes);
        bytes.extend(block);
        bytes
    })
}

/// A name, a value and further blocks.
fn block(name: &str, is_text: bool, value: &[u8], children: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; 2];
    // The length of a text is in characters.
    let length = if is_text { value.len() / 2 } else { value.len() };
    bytes.extend((length as u16).to_le_bytes());
    bytes.extend(u16::from(is_text).to_le_bytes());
    bytes.extend(wide(name));
    pad(&mut bytes);
    bytes.extend(value);
    if !children.is_empty() {
        pad(&mut bytes);
        bytes.extend(children);
    }
    let size = bytes.len() as u16;
    bytes[..2].copy_from_slice(&size.to_le_bytes());
    bytes
}
