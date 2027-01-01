//! The folders of the app, and its settings.

use std::path::{Path, PathBuf};

use screenshot_output::Surroundings;
use screenshot_settings::Settings;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_Pictures, FOLDERID_RoamingAppData, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::{GUID, PCWSTR};

use crate::texts;

const NAME: &str = "Screenshot";

#[derive(Debug, Clone)]
pub struct Home {
    settings: PathBuf,
    backdrops: PathBuf,
    /// Images that a thumbnail stands for. They go after a day.
    pub thumbnails: PathBuf,
    /// The captures that are kept.
    pub history: PathBuf,
    /// The last seconds of a screen, as long as the user wants them.
    pub replay: PathBuf,
    save_folder: PathBuf,
}

/// A folder of the user, wherever they have moved it.
fn known(folder: &GUID) -> Option<PathBuf> {
    // SAFETY: The system allocates the text, and it is freed once it was copied.
    unsafe {
        let path = SHGetKnownFolderPath(folder, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let copy = path.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(path.0.cast_const().cast()));
        copy
    }
}

impl Home {
    pub fn of_user() -> Option<Self> {
        let (roaming, local) = (known(&FOLDERID_RoamingAppData)?.join(NAME), known(&FOLDERID_LocalAppData)?.join(NAME));
        let pictures = known(&FOLDERID_Pictures).unwrap_or_else(|| roaming.clone());
        Some(Self {
            settings: roaming.join("settings.json"),
            backdrops: roaming.join("Backdrops"),
            thumbnails: local.join("Thumbnails"),
            history: local.join("History"),
            replay: local.join("Replay"),
            save_folder: pictures.join("Screenshots"),
        })
    }

    /// Everything in one folder, so that a check leaves what belongs to the user alone.
    pub fn within(folder: &Path) -> Self {
        Self {
            settings: folder.join("settings.json"),
            backdrops: folder.join("Backdrops"),
            thumbnails: folder.join("Thumbnails"),
            history: folder.join("History"),
            replay: folder.join("Replay"),
            save_folder: folder.join("Saved"),
        }
    }

    pub fn load(&self) -> Settings {
        Settings::load(&self.settings)
    }

    pub fn save(&self, settings: &Settings) -> std::io::Result<()> {
        settings.save(&self.settings)
    }

    pub fn surroundings(&self) -> Surroundings {
        Surroundings {
            save_folder: self.save_folder.clone(),
            file_name: texts::FILE_NAME.get().to_owned(),
            backdrops: self.backdrops.clone(),
            wallpaper: wallpaper(),
        }
    }
}

/// The picture on the desktop, if there is one.
fn wallpaper() -> Option<PathBuf> {
    let mut path = [0_u16; 1024];
    // SAFETY: The system gets the length along with the place for the text, which stays terminated.
    unsafe {
        let place = Some(path.as_mut_ptr().cast());
        let length = path.len() as u32 - 1;
        SystemParametersInfoW(SPI_GETDESKWALLPAPER, length, place, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()?;
        PCWSTR(path.as_ptr()).to_string().ok().filter(|path| !path.is_empty()).map(PathBuf::from)
    }
}
