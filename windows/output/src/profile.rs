//! The color profile of sRGB, for formats that cannot say it in another way.

/// Points of the curve. As many as in the profile that came with the first Windows that knew sRGB.
const POINTS: u16 = 1024;

/// The white of the color space that profiles translate to. Like all lengths of vectors here in parts of 65536.
const WHITE: [u32; 3] = [0xF6D6, 0x1_0000, 0xD32D];
const RED: [u32; 3] = [0x6FA2, 0x38F5, 0x0390];
const GREEN: [u32; 3] = [0x6299, 0xB785, 0x18DA];
const BLUE: [u32; 3] = [0x24A0, 0x0F84, 0xB6CF];

/// Of the header, and of an entry in the table behind it.
const HEADER: usize = 128;
const ENTRY: usize = 12;

/// An ICC profile of version 2, which every program can read. It tells nothing about the computer.
pub fn srgb() -> Vec<u8> {
    let parts: [(&[&[u8; 4]], Vec<u8>); 7] = [
        (&[b"desc"], description("sRGB")),
        (&[b"cprt"], [b"text\0\0\0\0".as_slice(), b"No copyright, use freely\0"].concat()),
        (&[b"wtpt"], vector(WHITE)),
        (&[b"rXYZ"], vector(RED)),
        (&[b"gXYZ"], vector(GREEN)),
        (&[b"bXYZ"], vector(BLUE)),
        // All three have the same.
        (&[b"rTRC", b"gTRC", b"bTRC"], curve()),
    ];
    let count: usize = parts.iter().map(|(names, _)| names.len()).sum();
    let begin = HEADER + 4 + count * ENTRY;
    let (mut table, mut data) = ((count as u32).to_be_bytes().to_vec(), Vec::new());
    for (names, content) in parts {
        for name in names {
            table.extend(*name);
            table.extend(((begin + data.len()) as u32).to_be_bytes());
            table.extend((content.len() as u32).to_be_bytes());
        }
        data.extend(content);
        data.resize(data.len().next_multiple_of(4), 0);
    }

    let mut profile = ((begin + data.len()) as u32).to_be_bytes().to_vec();
    profile.extend([0; 4]);
    // Version 2.1, a display with red, green and blue, and a date that says nothing.
    profile.extend(b"\x02\x10\0\0mntrRGB XYZ \x07\xEA\0\x01\0\x01\0\0\0\0\0\0acsp");
    profile.extend([0; 28]);
    profile.extend(WHITE.into_iter().flat_map(u32::to_be_bytes));
    profile.resize(HEADER, 0);
    profile.extend(table);
    profile.extend(data);
    profile
}

fn vector(values: [u32; 3]) -> Vec<u8> {
    b"XYZ \0\0\0\0".iter().copied().chain(values.into_iter().flat_map(u32::to_be_bytes)).collect()
}

/// The name in ASCII. The places for it in other alphabets stay empty.
fn description(name: &str) -> Vec<u8> {
    let mut bytes = b"desc\0\0\0\0".to_vec();
    bytes.extend((name.len() as u32 + 1).to_be_bytes());
    bytes.extend(name.bytes());
    bytes.extend([0; 1 + 4 + 4 + 2 + 1 + 67]);
    bytes
}

fn curve() -> Vec<u8> {
    let mut bytes = b"curv\0\0\0\0".to_vec();
    bytes.extend(u32::from(POINTS).to_be_bytes());
    for index in 0..POINTS {
        let value = f64::from(index) / f64::from(POINTS - 1);
        let light = if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) };
        bytes.extend(((light * 65535.0).round() as u16).to_be_bytes());
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(bytes: &[u8], at: usize) -> usize {
        u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
    }

    #[test]
    fn everything_is_where_the_table_says() {
        let profile = srgb();
        assert_eq!((profile.len(), number(&profile, 0)), (2512, 2512));
        assert_eq!((&profile[12..24], &profile[36..40]), (b"mntrRGB XYZ ".as_slice(), b"acsp".as_slice()));
        assert_eq!(number(&profile, HEADER), 9);
        for (index, (name, kind)) in [
            (b"desc", b"desc"),
            (b"cprt", b"text"),
            (b"wtpt", b"XYZ "),
            (b"rXYZ", b"XYZ "),
            (b"gXYZ", b"XYZ "),
            (b"bXYZ", b"XYZ "),
            (b"rTRC", b"curv"),
            (b"gTRC", b"curv"),
            (b"bTRC", b"curv"),
        ]
        .into_iter()
        .enumerate()
        {
            let entry = HEADER + 4 + index * ENTRY;
            let (start, length) = (number(&profile, entry + 4), number(&profile, entry + 8));
            assert_eq!((&profile[entry..entry + 4], &profile[start..start + 4]), (name.as_slice(), kind.as_slice()));
            assert!(start.is_multiple_of(4) && start + length <= profile.len());
        }
    }

    #[test]
    fn the_curve_is_that_of_srgb() {
        let curve = curve();
        let at = |index: usize| u16::from_be_bytes([curve[12 + index * 2], curve[13 + index * 2]]);
        assert_eq!((at(0), at(1023)), (0, 65535));
        // Half the value is about a fifth of the light.
        assert!((f64::from(at(512)) / 65535.0 - 0.2145).abs() < 0.0005);
        assert!((1..1024).all(|index| at(index) >= at(index - 1)));
    }

    /// White is what all three make together.
    #[test]
    fn the_colors_add_up_to_white() {
        for (index, white) in WHITE.into_iter().enumerate() {
            assert!((RED[index] + GREEN[index] + BLUE[index]).abs_diff(white) <= 16);
        }
    }
}
