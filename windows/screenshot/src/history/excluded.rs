//! The programs whose captures are not kept, as the setting stores them: an identifier on each line.

/// Like Windows, this makes no difference between capital and small letters.
pub fn contains(list: &str, program: Option<&str>) -> bool {
    let Some(program) = program.map(str::trim).filter(|program| !program.is_empty()) else { return false };
    let program = program.to_lowercase();
    list.lines().any(|line| line.trim().to_lowercase() == program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_program_however_it_is_written() {
        let list = "keepass.exe\r\n  Contoso.Bank_8wekyb3d8bbwe \n\n";
        assert!(contains(list, Some("KeePass.exe")) && contains(list, Some("contoso.bank_8wekyb3d8bbwe")));
        assert!(!contains(list, Some("pass.exe")) && !contains(list, Some("")) && !contains(list, None));
        assert!(!contains("", Some("keepass.exe")));
    }
}
