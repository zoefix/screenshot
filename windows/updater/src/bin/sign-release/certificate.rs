use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use crate::Result;
use crate::keys::Keys;

/// Comes with every Mac.
const OPENSSL: &str = "/usr/bin/openssl";
/// Twenty years, in days.
const LIFE: &str = "7300";
/// Good for signing programs, and for nothing else.
const CONFIGURATION: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/bin/sign-release/certificate.cnf");

/// A certificate for the key of the installers that is signed with the same key. Nobody vouches for it, so Windows warns
/// like before. But it shows who has signed a file, and notices when somebody has changed it since.
pub fn make(keys: &Keys) -> Result<String> {
    let mut openssl = Command::new(OPENSSL);
    openssl.args(["req", "-x509", "-new", "-sha256", "-days", LIFE, "-config", CONFIGURATION, "-key", "/dev/stdin"]);
    let answer = with_key(&mut openssl, keys)?;
    let certificate = String::from_utf8(answer.stdout)?;
    if answer.status.success() && certificate.starts_with("-----BEGIN CERTIFICATE-----") {
        Ok(certificate)
    } else {
        Err("OpenSSL did not make a certificate".into())
    }
}

/// Signs a program for Windows, and looks whether everything is right.
pub fn sign(program: &Path, keys: &Keys, certificate: &Path) -> Result<()> {
    let signed = program.with_extension("signed");
    let mut signer = Command::new("osslsigncode");
    signer.args(["sign", "-h", "sha256", "-n", "Screenshot", "-i", "https://github.com/zoefix/screenshot"]);
    signer.args(["-key", "/dev/stdin", "-certs"]).arg(certificate);
    signer.arg("-in").arg(program).arg("-out").arg(&signed);
    let answer = with_key(&mut signer, keys).map_err(|error| format!("osslsigncode does not start: {error}"))?;
    if !answer.status.success() {
        return Err(format!("{} was not signed", program.display()).into());
    }
    let verified =
        Command::new("osslsigncode").args(["verify", "-CAfile"]).arg(certificate).arg("-in").arg(&signed).output()?;
    if !verified.status.success() {
        return Err(format!("the signature of {} is not valid", program.display()).into());
    }
    std::fs::rename(signed, program)?;
    Ok(())
}

/// Runs a program that reads the key of the installers from its standard input.
fn with_key(program: &mut Command, keys: &Keys) -> Result<Output> {
    let mut process = program.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn()?;
    let mut input = process.stdin.take().ok_or("the program does not listen")?;
    input.write_all(keys.installers().as_bytes())?;
    drop(input);
    Ok(process.wait_with_output()?)
}
