/// Finds the SHA-256 of a file in the output of `sha256sum`: lines of `<hex>  <name>` or `<hex> *<name>`. In lowercase.
pub fn checksum(sums: &str, file_name: &str) -> Option<String> {
    let mut found = None;
    for line in sums.lines() {
        let Some((hash, name)) = line.split_once(' ') else { continue };
        if name.strip_prefix([' ', '*']) != Some(file_name) {
            continue;
        }
        // A broken line, or two for the same file: no checksum is better than a doubtful one.
        let is_sha256 = hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit());
        if !is_sha256 || found.is_some() {
            return None;
        }
        found = Some(hash.to_ascii_lowercase());
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "Screenshot-macOS.zip";

    fn hash(digit: &str) -> String {
        digit.repeat(64)
    }

    #[test]
    fn finds_a_file_among_others() {
        let sums = format!("{}  other.zip\n{}  {NAME}\n{} *install.sh\n", hash("1"), hash("A"), hash("b"));
        assert_eq!(checksum(&sums, NAME), Some(hash("a")));
        assert_eq!(checksum(&sums, "install.sh"), Some(hash("b")));
        assert_eq!(checksum(&sums, "missing.zip"), None);
    }

    #[test]
    fn reads_files_from_other_systems() {
        assert_eq!(checksum(&format!("{} *{NAME}\r\n", hash("c")), NAME), Some(hash("c")));
        assert_eq!(checksum(&format!("{}  {NAME}", hash("c")), NAME), Some(hash("c")));
    }

    #[test]
    fn the_name_has_to_match_exactly() {
        let sums = format!("{0}  old-{NAME}\n{0}  {NAME}.sig\n{0}  ./{NAME}\n{0}   {NAME}\n{0} {NAME}\n", hash("d"));
        assert_eq!(checksum(&sums, NAME), None);
        assert_eq!(checksum(&format!("{}  {NAME}", hash("d")), &NAME.to_lowercase()), None);
    }

    #[test]
    fn rejects_broken_and_contradictory_lines() {
        for broken in ["", "abc", &"d".repeat(63), &"d".repeat(65), &"g".repeat(64)] {
            assert_eq!(checksum(&format!("{broken}  {NAME}"), NAME), None, "{broken}");
        }
        let twice = format!("{}  {NAME}\n{}  {NAME}\n", hash("1"), hash("2"));
        assert_eq!(checksum(&twice, NAME), None);
        assert_eq!(checksum("", NAME), None);
    }
}
