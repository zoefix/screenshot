//! For the Mac of the maintainer, and for nobody else.
//!
//! - `new-keys <backup.dmg>` makes the keys of the releases, once and for all. The secret halves go into the keychain and
//!   into an encrypted backup, and nowhere else. The public halves go next to this program, and into every app.
//! - `restore <backup.dmg>` puts them into the keychain of another Mac.
//! - `sign <folder>` signs the files of a release: the installers, and then the checksums of everything.
//!
//! macOS asks whether the keys may be used. They only ever go through pipes, because everybody can see the arguments of a
//! program, and nothing that was on a disk once is gone for sure.

mod certificate;
mod folder;
mod keychain;
mod keys;
mod password;
mod vault;

use std::env;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use screenshot_update::ReleaseKey;

use keys::{Keys, hexadecimal};
use vault::Vault;

/// What every app trusts when it looks for updates.
const RELEASE_KEY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/release-key.txt");
/// What Windows shows as the signer of an installer. Nobody vouches for it but this project.
const CERTIFICATE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/release-certificate.pem");

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let result = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["new-keys", backup] => make_keys(Path::new(backup)),
        ["restore", backup] => restore(Path::new(backup)),
        ["sign", folder] => sign(Path::new(folder)),
        _ => Err("usage: sign-release new-keys <backup.dmg> | restore <backup.dmg> | sign <folder>".into()),
    };
    match result {
        Ok(done) => {
            println!("{done}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn make_keys(backup: &Path) -> Result<String> {
    // Every app out there trusts only the key it came with.
    if trusted()?.is_some() {
        return Err("there are keys already, and no installed app would accept others".into());
    }
    // Before anything is made, there has to be a safe place for the copy.
    let vault = Vault::create(backup)?;
    let keys = Keys::random()?;
    let certificate = certificate::make(&keys)?;
    vault.write(&keys)?;
    keychain::keep(&keys)?;
    // Only what comes back is worth being published.
    if keychain::find()? != keys {
        return Err("the keychain has other keys than the ones that were just made".into());
    }
    vault.close()?;
    fs::write(RELEASE_KEY, format!("{}\n", hexadecimal(&keys.updates().pk[..])))?;
    fs::write(CERTIFICATE, certificate)?;
    Ok(format!("The keys are in the keychain as {}, and in {}.", keychain::SERVICE, backup.display()))
}

fn restore(backup: &Path) -> Result<String> {
    let trusted = trusted()?.ok_or("there are no keys yet")?;
    let vault = Vault::open(backup)?;
    let keys = vault.read()?;
    vault.close()?;
    if !belongs(&keys, &trusted) {
        return Err("these keys do not belong to release-key.txt".into());
    }
    keychain::keep(&keys)?;
    Ok(format!("The keys are in the keychain as {}.", keychain::SERVICE))
}

fn sign(folder: &Path) -> Result<String> {
    let trusted = trusted()?.ok_or("there are no keys yet")?;
    let keys = keychain::find()?;
    if !belongs(&keys, &trusted) {
        return Err("the keys in the keychain do not belong to release-key.txt".into());
    }
    folder::sign(folder, &keys, &trusted, Path::new(CERTIFICATE))
}

fn trusted() -> Result<Option<ReleaseKey>> {
    Ok(ReleaseKey::parse(&fs::read_to_string(RELEASE_KEY)?))
}

fn belongs(keys: &Keys, trusted: &ReleaseKey) -> bool {
    ReleaseKey::parse(&hexadecimal(&keys.updates().pk[..])).as_ref() == Some(trusted)
}
