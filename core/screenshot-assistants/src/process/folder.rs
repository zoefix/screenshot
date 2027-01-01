use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// Makes a folder, and its parents, that only this user can look into.
pub(crate) fn private(folder: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

/// Always a new file: whatever is there already may be a link that leads out of our folder.
pub(crate) fn write(file: &Path, text: &str) -> io::Result<()> {
    let _ = fs::remove_file(file);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file: File = options.open(file)?;
    file.write_all(text.as_bytes())
}

/// Whether new files may appear in a folder.
#[cfg(unix)]
pub(crate) fn writable(folder: &Path, yes: bool) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(folder, fs::Permissions::from_mode(if yes { 0o700 } else { 0o500 }))
}

/// For those that are shut in. This process itself may always write there.
#[cfg(windows)]
pub(crate) fn writable(folder: &Path, yes: bool) -> io::Result<()> {
    super::keeper::open_to_all(folder, yes)
}

#[cfg(not(any(unix, windows)))]
pub(crate) fn writable(_folder: &Path, _yes: bool) -> io::Result<()> {
    Ok(())
}

pub(crate) fn remove(folder: &Path) {
    if fs::remove_dir_all(folder).is_err() {
        // Some are closed while they are in use, and stay so after a sudden end.
        open(folder);
        let _ = fs::remove_dir_all(folder);
    }
}

/// Makes a folder and all in it writable again. Follows no links: what they lead to belongs to somebody else.
fn open(folder: &Path) {
    let is_folder = fs::symlink_metadata(folder).is_ok_and(|about| about.is_dir());
    if is_folder && writable(folder, true).is_ok() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            open(&entry.path());
        }
    }
}
