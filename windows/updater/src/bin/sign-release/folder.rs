use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use screenshot_update::{ReleaseKey, checksum};

use crate::keys::{Keys, hexadecimal};
use crate::{Result, certificate};

const SUMS: &str = "SHA256SUMS.txt";
const SIGNATURE: &str = "SHA256SUMS.txt.sig";
/// A release without one of them would leave somebody without updates.
const INSTALLERS: [&str; 2] = ["Screenshot-Windows-x64.exe", "Screenshot-Windows-arm64.exe"];

/// Signs the installers, writes down the checksums of everything in the folder, and signs those as well.
pub fn sign(folder: &Path, keys: &Keys, trusted: &ReleaseKey, certificate: &Path) -> Result<String> {
    for installer in INSTALLERS {
        certificate::sign(&folder.join(installer), keys, certificate)?;
    }
    let sums = checksums(folder)?;
    let signature = hexadecimal(keys.updates().sk.sign(&sums, None).as_ref());
    // The same questions that every app is going to ask.
    if !trusted.has_signed(&sums, &signature) {
        return Err("the signature is not the one of release-key.txt".into());
    }
    let text = str::from_utf8(&sums)?;
    if let Some(missing) = INSTALLERS.into_iter().find(|name| checksum(text, name).is_none()) {
        return Err(format!("there is no checksum for {missing}").into());
    }
    fs::write(folder.join(SUMS), &sums)?;
    fs::write(folder.join(SIGNATURE), format!("{signature}\n"))?;
    Ok(format!("{} files are ready in {}.", text.lines().count(), folder.display()))
}

/// What `shasum` says about all files but its own, in the order of their names.
fn checksums(folder: &Path) -> Result<Vec<u8>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(folder)? {
        let name = entry?.file_name().into_string().map_err(|_| "a file has a strange name")?;
        if ![SUMS, SIGNATURE].contains(&name.as_str()) {
            names.push(name);
        }
    }
    names.sort();
    let mut shasum = Command::new("/usr/bin/shasum");
    let answer = shasum.args(["-a", "256", "--"]).args(names).current_dir(folder).stderr(Stdio::inherit()).output()?;
    if answer.status.success() { Ok(answer.stdout) } else { Err("the checksums were not made".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Signs copies of real installers with keys that nobody trusts. `SIGNED` stays there, for Windows to look at.
    #[test]
    #[ignore = "needs osslsigncode, and folders as INSTALLERS and SIGNED"]
    fn signs_a_whole_release() {
        let [installers, signed] =
            ["INSTALLERS", "SIGNED"].map(|name| std::path::PathBuf::from(std::env::var_os(name).unwrap()));
        fs::create_dir(&signed).unwrap();
        for name in INSTALLERS {
            fs::copy(installers.join(name), signed.join(name)).unwrap();
        }
        fs::write(signed.join("Screenshot-macOS.zip"), "an app").unwrap();
        let keys = Keys::random().unwrap();
        let trusted = ReleaseKey::parse(&hexadecimal(&keys.updates().pk[..])).unwrap();
        let certificate = signed.with_extension("pem");
        fs::write(&certificate, certificate::make(&keys).unwrap()).unwrap();

        sign(&signed, &keys, &trusted, &certificate).unwrap();
        let sums = fs::read(signed.join(SUMS)).unwrap();
        let text = str::from_utf8(&sums).unwrap();
        assert_eq!(text.lines().count(), 3);
        assert!(trusted.has_signed(&sums, &fs::read_to_string(signed.join(SIGNATURE)).unwrap()));
        for name in INSTALLERS {
            assert_ne!(fs::read(signed.join(name)).unwrap(), fs::read(installers.join(name)).unwrap());
        }
        // Somebody else's keys do not get that far.
        assert!(sign(&signed, &Keys::random().unwrap(), &trusted, &certificate).is_err());
    }
}
