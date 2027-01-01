//! What is known about a picture besides its pixels.

use screenshot_output::Source;
use screenshot_settings::OutputStyle;
use screenshot_store::HistoryEntry;

use super::Kind;

/// Whatever is made out of a picture goes the same way as the picture itself, and keeps this.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Details {
    pub kind: Kind,
    pub source: Source,
    /// The identifiers of all programs that it shows, the most important one first. None when nobody knows.
    pub programs: Option<Vec<String>>,
    /// The look that the user has picked for this one.
    pub style: Option<OutputStyle>,
}

impl Details {
    /// For a picture of which nobody knows all programs.
    pub fn new(kind: Kind, source: Source) -> Self {
        Self { kind, source, programs: None, style: None }
    }

    /// For one from the clipboard or from a file, which shows nothing of this computer.
    pub fn imported() -> Self {
        Self { programs: Some(Vec::new()), ..Self::new(Kind::Imported, Source::default()) }
    }

    pub fn of(entry: &HistoryEntry) -> Self {
        let program = entry.apps.as_ref().and_then(|programs| programs.first()).cloned();
        Self {
            kind: Kind::named(&entry.kind).unwrap_or(Kind::Selection),
            source: Source { app: entry.app_name.clone(), window: None, program },
            programs: entry.apps.clone(),
            style: OutputStyle::ALL.iter().copied().find(|style| style.text() == entry.style),
        }
    }

    /// The programs that it shows, for whoever must not see some of them. If nobody has written them down, the name of the
    /// one that is known has to do.
    pub fn shown(&self) -> Vec<String> {
        if let Some(programs) = &self.programs {
            return programs.clone();
        }
        let named = self.source.app.as_ref().map(|name| format!("{}.exe", name.to_lowercase()));
        self.source.program.clone().into_iter().chain(named).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;

    fn entry(app: Option<&str>, programs: Option<&[&str]>) -> HistoryEntry {
        HistoryEntry {
            id: "1".into(),
            date: SystemTime::UNIX_EPOCH,
            kind: "window".into(),
            app_name: app.map(str::to_owned),
            apps: programs.map(|programs| programs.iter().map(|&program| program.to_owned()).collect()),
            width: 1,
            height: 1,
            scale: 1.0,
            is_shaped: false,
            style: "framed in gold".into(),
            has_marks: false,
            text: None,
            is_temporary: false,
        }
    }

    #[test]
    fn a_capture_tells_what_it_shows() {
        let known = Details::of(&entry(Some("Notepad"), Some(&["notepad.exe", "keepass.exe"])));
        assert_eq!((known.kind, known.style), (Kind::Window, None));
        assert_eq!(known.source.program.as_deref(), Some("notepad.exe"));
        assert_eq!(known.shown(), ["notepad.exe", "keepass.exe"]);
    }

    /// Captures of earlier versions have no list, and a password manager is one all the same.
    #[test]
    fn without_a_list_the_name_has_to_do() {
        assert_eq!(Details::of(&entry(Some("KeePass"), None)).shown(), ["keepass.exe"]);
        assert!(Details::of(&entry(None, None)).shown().is_empty() && Details::imported().shown().is_empty());
        let source = Source { program: Some("1password.exe".into()), app: Some("1Password".into()), window: None };
        assert_eq!(Details::new(Kind::Selection, source).shown(), ["1password.exe", "1password.exe"]);
    }
}
