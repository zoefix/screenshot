use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::Result;
use crate::keys::Keys;
use crate::password::Password;

const HDIUTIL: &str = "/usr/bin/hdiutil";
/// How often to ask a volume to go, and how long to wait in between.
const TRIES: u32 = 10;
const PAUSE: Duration = Duration::from_millis(500);
const FILE: &str = "Screenshot 金鑰.txt";
/// What stands before the keys.
const MARK: &str = "KEYS ";

/// The backup: a disk image that macOS has encrypted with a password. As long as this exists, the image is open.
#[derive(Debug)]
pub struct Vault {
    image: PathBuf,
    folder: PathBuf,
    is_open: bool,
}

impl Vault {
    pub fn create(image: &Path) -> Result<Self> {
        if image.extension().is_none_or(|extension| extension != "dmg") || image.exists() {
            return Err(format!("{} has to be a new file that ends with .dmg", image.display()).into());
        }
        Self::lock(image, &Password::choose()?)
    }

    pub fn open(image: &Path) -> Result<Self> {
        Self::unlock(image, &Password::enter()?)
    }

    fn lock(image: &Path, password: &Password) -> Result<Self> {
        let wishes = ["create", "-size", "16m", "-fs", "APFS", "-volname", "Screenshot", "-encryption", "AES-256"];
        hdiutil(&wishes, image, password).map_err(|_| "there is no backup, so no keys were made")?;
        Self::unlock(image, password)
    }

    fn unlock(image: &Path, password: &Password) -> Result<Self> {
        let list = hdiutil(&["attach", "-nobrowse", "-noautoopen", "-plist"], image, password)
            .map_err(|_| "the backup cannot be opened, perhaps because the password is another one")?;
        let folder = mount_point(&list).ok_or("the backup has no volume")?;
        Ok(Self { image: image.to_owned(), folder, is_open: true })
    }

    pub fn write(&self, keys: &Keys) -> Result<()> {
        let mut file = File::create_new(self.folder.join(FILE))?;
        write!(
            file,
            "Screenshot（Windows 版）的發布金鑰\n\n\
             這些金鑰用來證明更新是你發布的。拿到它們的人，可以發布假的更新；弄丟它們，\n\
             已經安裝的 Windows 版就再也不能自動更新。不要傳給任何人，也不要放到網路上。\n\n\
             換新的 Mac 時，在專案資料夾執行下面這一行，就會放回鑰匙圈：\n\n\
             cargo run --release --manifest-path windows/Cargo.toml --package screenshot-updater \
             --features signing --bin sign-release -- restore \"{}\"\n\n\
             {MARK}{}\n",
            self.image.display(),
            keys.text()
        )?;
        file.sync_all()?;
        if self.read()? == *keys {
            Ok(())
        } else {
            Err("the backup has other keys than the ones that were made".into())
        }
    }

    pub fn read(&self) -> Result<Keys> {
        let text = fs::read_to_string(self.folder.join(FILE))?;
        let line = text.lines().find_map(|line| line.strip_prefix(MARK)).ok_or("the backup has no keys")?;
        Keys::parse(line.trim()).ok_or_else(|| "the keys in the backup are damaged".into())
    }

    /// Everything is on the disk only after this.
    pub fn close(mut self) -> Result<()> {
        self.is_open = false;
        if detach(&self.folder) { Ok(()) } else { Err(format!("{} is still open", self.image.display()).into()) }
    }
}

impl Drop for Vault {
    /// Whatever went wrong, the image does not stay open.
    fn drop(&mut self) {
        if self.is_open {
            detach(&self.folder);
        }
    }
}

/// Does something with the image, and returns what the program has said.
fn hdiutil(wishes: &[&str], image: &Path, password: &Password) -> Result<String> {
    let mut command = Command::new(HDIUTIL);
    command.args(wishes).arg("-stdinpass").arg(image);
    let mut process = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let mut input = process.stdin.take().ok_or("hdiutil does not listen")?;
    input.write_all(password.bytes())?;
    drop(input);
    let answer = process.wait_with_output()?;
    if answer.status.success() { Ok(String::from_utf8(answer.stdout)?) } else { Err("hdiutil has failed".into()) }
}

/// The system may be looking into a new volume, and then it cannot go for a moment.
fn detach(folder: &Path) -> bool {
    (0..TRIES).any(|time| {
        if time > 0 {
            thread::sleep(PAUSE);
        }
        let mut command = Command::new(HDIUTIL);
        command.arg("detach").arg(folder).arg("-quiet").status().is_ok_and(|status| status.success())
    })
}

/// Where the volume is, from the list that `hdiutil` gives.
fn mount_point(list: &str) -> Option<PathBuf> {
    let (_, rest) = list.split_once("<key>mount-point</key>")?;
    let (_, rest) = rest.split_once("<string>")?;
    rest.split_once("</string>").map(|(folder, _)| PathBuf::from(folder))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_volume() {
        let list = "<dict><key>dev-entry</key><string>/dev/disk9s1</string><key>mount-point</key>\n\t<string>/Volumes/Screenshot 1</string></dict>";
        assert_eq!(mount_point(list), Some(PathBuf::from("/Volumes/Screenshot 1")));
        assert_eq!(mount_point("<dict/>"), None);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn keeps_the_keys_behind_the_password() {
        let image = std::env::temp_dir().join(format!("sign-release-{}.dmg", std::process::id()));
        let keys = Keys::random().unwrap();
        let vault = Vault::lock(&image, &"open sesame".into()).unwrap();
        vault.write(&keys).unwrap();
        assert!(vault.write(&keys).is_err(), "it never replaces keys");
        vault.close().unwrap();

        let text = keys.text();
        assert!(!fs::read(&image).unwrap().windows(text.len()).any(|bytes| bytes == text.as_bytes()));
        assert!(Vault::create(&image).is_err(), "nor another backup");
        assert!(Vault::unlock(&image, &"open sesam".into()).is_err());
        let vault = Vault::unlock(&image, &"open sesame".into()).unwrap();
        assert_eq!(vault.read().unwrap(), keys);
        let folder = vault.folder.clone();
        drop(vault);
        assert!(!folder.join(FILE).exists(), "it is still open");
        fs::remove_file(&image).unwrap();
    }
}
