//! H.264 and HEVC streams, in which a start code separates the units.

/// The units, without start codes.
pub fn units(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = find_start(data).map(|start| &data[start + 3..]);
    std::iter::from_fn(move || {
        let data = rest?;
        let end = find_start(data);
        rest = end.map(|end| &data[end + 3..]);
        let unit = &data[..end.unwrap_or(data.len())];
        // A unit never ends with a zero. Those that are there belong to the next start code.
        let length = unit.iter().rposition(|byte| *byte != 0).map_or(0, |last| last + 1);
        Some(&unit[..length])
    })
}

/// The first byte of each unit, which says what it is. Looks only as far into the data as somebody asks.
pub fn kinds(data: &[u8]) -> impl Iterator<Item = u8> {
    let mut rest = data;
    std::iter::from_fn(move || {
        rest = &rest[find_start(rest)? + 3..];
        rest.first().copied()
    })
}

/// Where the next three bytes 0, 0, 1 are.
fn find_start(data: &[u8]) -> Option<usize> {
    let mut last = 2;
    while let Some(byte) = data.get(last) {
        match byte {
            0 => last += 1,
            1 if data[last - 1] == 0 && data[last - 2] == 0 => return Some(last - 2),
            // This byte can only be the end of a start code, so none begins before it.
            _ => last += 3,
        }
    }
    None
}

/// The bytes that count. After two zeros there may be a three that only prevents something that looks like a start
/// code.
pub fn without_padding(unit: &[u8]) -> Vec<u8> {
    let mut zeros = 0;
    let mut bytes = Vec::with_capacity(unit.len());
    for byte in unit {
        if zeros >= 2 && *byte == 3 {
            zeros = 0;
            continue;
        }
        zeros = if *byte == 0 { zeros + 1 } else { 0 };
        bytes.push(*byte);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_all_units() {
        let data = [9, 0, 0, 0, 1, 7, 7, 0, 0, 1, 8, 0, 0, 0, 1, 5, 1, 0, 1, 6, 0];
        let found: Vec<&[u8]> = units(&data).collect();
        let expected: [&[u8]; 3] = [&[7, 7], &[8], &[5, 1, 0, 1, 6]];
        assert_eq!(found, expected);
        assert_eq!(units(&[1, 2, 3]).count(), 0);
        assert!(kinds(&data).eq([7, 8, 5]));
        assert_eq!(kinds(&[0, 0, 1]).count(), 0);
    }

    #[test]
    fn removes_what_prevents_start_codes() {
        assert_eq!(without_padding(&[1, 0, 0, 3, 1, 0, 0, 3, 0, 0, 3]), [1, 0, 0, 1, 0, 0, 0, 0]);
    }
}
