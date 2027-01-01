//! Programs whose pictures never leave this computer.

use crate::history::is_listed;

/// What passwords are kept in, whether the user has thought of it or not. These are parts of the names of programs and
/// packages, in small letters and without spaces.
const VAULTS: [&str; 12] = [
    "1password",
    "bitwarden",
    "keepass",
    "lastpass",
    "dashlane",
    "enpass",
    "nordpass",
    "protonpass",
    "keeperpassword",
    "keepersecurity",
    "roboform",
    "robotaskbar",
];

/// The same for programs of Windows and for others whose names mean nothing by themselves: the editor and the generator
/// of RoboForm, the Credential Manager, the window that asks for a password, and the settings, which have passwords of
/// networks and passkeys.
const OTHERS: [&str; 6] = [
    "identities.exe",
    "passwordgenerator.exe",
    "credwiz.exe",
    "credentialuibroker.exe",
    "systemsettings.exe",
    "windows.immersivecontrolpanel_cw5n1h2txyewy",
];

/// `program` is the name of its file or the family of its package, as the history knows it. `excluded` is the list of
/// the user.
pub fn is_private(program: &str, excluded: &str) -> bool {
    let name: String = program.chars().filter(|letter| !letter.is_whitespace()).flat_map(char::to_lowercase).collect();
    VAULTS.iter().any(|part| name.contains(part))
        || OTHERS.contains(&name.as_str())
        || is_listed(excluded, Some(program))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords_are_nobodys_business() {
        for program in [
            "1password.exe",
            "Bitwarden.exe",
            "8bitSolutionsLLC.bitwardendesktop_h4e712dmw3xyy",
            "KeePass.exe",
            "keepassxc.exe",
            "lastpass.exe",
            "Dashlane.exe",
            "enpass.exe",
            "nordpass.exe",
            "protonpass.exe",
            "Proton Pass",
            "keeperpasswordmanager.exe",
            "robotaskbaricon.exe",
            "identities.exe",
            "credwiz.exe",
            "CredentialUIBroker.exe",
            "windows.immersivecontrolpanel_cw5n1h2txyewy",
        ] {
            assert!(is_private(program, ""), "{program}");
        }
        for program in ["notepad.exe", "chrome.exe", "explorer.exe", "contoso.bank_8wekyb3d8bbwe", "passage.exe", ""] {
            assert!(!is_private(program, ""), "{program}");
        }
    }

    #[test]
    fn the_user_can_add_others() {
        let list = "chrome.exe\r\n  Contoso.Bank_8wekyb3d8bbwe \n";
        assert!(is_private("Chrome.exe", list) && is_private("contoso.bank_8wekyb3d8bbwe", list));
        assert!(!is_private("msedge.exe", list) && !is_private("", "\n\n"));
    }
}
