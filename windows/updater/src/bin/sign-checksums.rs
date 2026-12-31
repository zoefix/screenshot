//! For the Mac of the maintainer, and for nobody else.
//!
//! - `new-key` makes the key of the releases, once and for all. The secret half goes into the keychain and never leaves
//!   this Mac. The public half goes into `release-key.txt`, and with it into every app.
//! - `sign SHA256SUMS.txt` signs the checksums of a release. macOS asks each time whether the key may be used.

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

use ed25519_compact::{KeyPair, Seed};
use screenshot_update::{ReleaseKey, checksum};

const PUBLIC_HALF: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/release-key.txt");
const KEYCHAIN: &str = "/usr/bin/security";
/// What the entry in the keychain is called.
const ACCOUNT: &str = "Screenshot";
const SERVICE: &str = "io.github.zoefix.screenshot.release-key";
/// A release without one of them would leave somebody without updates.
const FILES: [&str; 2] = ["Screenshot-Windows-x64.exe", "Screenshot-Windows-arm64.exe"];

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let result = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["new-key"] => make_key(),
        ["sign", file] => sign(Path::new(file)),
        _ => Err("usage: sign-checksums new-key | sign <SHA256SUMS.txt>".into()),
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

fn make_key() -> Result<String> {
    // Every app out there trusts only the key it came with.
    if public_half()?.is_some() {
        return Err("there is a key already, and no installed app would accept another one".into());
    }
    let mut seed = [0; 32];
    File::open("/dev/urandom")?.read_exact(&mut seed)?;
    let pair = KeyPair::from_seed(Seed::new(seed));
    keep(&hexadecimal(&seed))?;
    // Only what comes back is worth being published.
    if stored_key()?.pk != pair.pk {
        return Err("the keychain has another key than the one that was just made".into());
    }
    fs::write(PUBLIC_HALF, format!("{}\n", hexadecimal(&pair.pk[..])))?;
    Ok(format!("The key is in the keychain as {SERVICE}, and its public half in {PUBLIC_HALF}."))
}

fn sign(file: &Path) -> Result<String> {
    let trusted = public_half()?.ok_or("there is no key yet")?;
    let sums = fs::read(file)?;
    let text = str::from_utf8(&sums)?;
    if let Some(missing) = FILES.into_iter().find(|name| checksum(text, name).is_none()) {
        return Err(format!("there is no checksum for {missing}").into());
    }
    let signature = hexadecimal(stored_key()?.sk.sign(&sums, None).as_ref());
    // The same question that every app is going to ask.
    if !trusted.has_signed(&sums, &signature) {
        return Err("the key in the keychain does not belong to release-key.txt".into());
    }
    let mut place = file.as_os_str().to_owned();
    place.push(".sig");
    fs::write(&place, format!("{signature}\n"))?;
    Ok(format!("The signature is in {}.", Path::new(&place).display()))
}

fn public_half() -> Result<Option<ReleaseKey>> {
    Ok(ReleaseKey::parse(&fs::read_to_string(PUBLIC_HALF)?))
}

/// Refuses to replace anything. The secret goes through a pipe, because everybody can see the arguments of a program.
fn keep(secret: &str) -> Result<()> {
    let mut keychain = Command::new(KEYCHAIN).arg("-i").stdin(Stdio::piped()).spawn()?;
    let mut orders = keychain.stdin.take().ok_or("the keychain does not listen")?;
    // Without a program that may read it, macOS asks every time.
    writeln!(orders, "add-generic-password -a {ACCOUNT} -s {SERVICE} -T \"\" -w {secret}")?;
    drop(orders);
    if keychain.wait()?.success() { Ok(()) } else { Err("the keychain did not take the key".into()) }
}

fn stored_key() -> Result<KeyPair> {
    let find = ["find-generic-password", "-a", ACCOUNT, "-s", SERVICE, "-w"];
    let answer = Command::new(KEYCHAIN).args(find).stderr(Stdio::inherit()).output()?;
    if !answer.status.success() {
        return Err("the keychain did not give the key away".into());
    }
    let secret = String::from_utf8(answer.stdout)?;
    let seed = seed(secret.trim()).ok_or("the entry in the keychain is no key")?;
    KeyPair::try_from_seed(seed).map_err(|error| error.to_string().into())
}

fn seed(secret: &str) -> Option<Seed> {
    let mut seed = [0; 32];
    if secret.len() != 2 * seed.len() || !secret.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    for (index, byte) in seed.iter_mut().enumerate() {
        *byte = u8::from_str_radix(secret.get(2 * index..2 * index + 2)?, 16).ok()?;
    }
    Some(Seed::new(seed))
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_has_kept() {
        let bytes: [u8; 32] = std::array::from_fn(|index| index as u8 * 7 + 1);
        assert_eq!(seed(&hexadecimal(&bytes)).unwrap()[..], bytes);
        for wrong in ["", "00", &"0".repeat(63), &"g".repeat(64), &"+1".repeat(32)] {
            assert!(seed(wrong).is_none(), "{wrong}");
        }
    }
}
