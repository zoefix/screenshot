use std::io::{self, Write};
use std::time::Duration;

use screenshot_settings::{News, UpdateState};
use screenshot_update::{ReleaseKey, is_newer};
use windows::Win32::Foundation::{
    ERROR_ACCESS_DISABLED_BY_POLICY, ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION, ERROR_VIRUS_DELETED,
    ERROR_VIRUS_INFECTED, WIN32_ERROR,
};

use super::fetch::{FetchError, Network, Request, fetch, fetch_all};
use super::offer::{Offer, SETUP};
use super::source::Source;
use super::trust::{release_key, signed_checksum};
use crate::VERSION;
use crate::problem::{Problem, Trouble};
use crate::report::Report;
use crate::system::{Download, SetupFile, WinHttp, Workspace, is_installed, launch, wait_for};

/// Room for the installer and for what it unpacks, which is about three times as much.
const SPACE_PER_SETUP: u64 = 5;

/// Why nothing was installed, along with what is known about the new version.
#[derive(Debug)]
pub struct Failure {
    pub news: Option<Box<News>>,
    pub trouble: Trouble,
}

impl From<Trouble> for Failure {
    fn from(trouble: Trouble) -> Self {
        Self { news: None, trouble }
    }
}

/// Asks whether there is something newer.
pub fn check() -> Result<UpdateState, Trouble> {
    let offer = Offer::latest(&network()?, &source())?.filter(Offer::is_newer);
    Ok(offer.map_or(UpdateState::Current, |offer| UpdateState::Available { news: offer.news }))
}

/// Gets the newest version and starts its setup. That one ends this program as soon as it needs its place, so whoever
/// gets back from here knows that nothing has changed.
pub fn install(report: &mut Report<impl Write>) -> Result<(), Failure> {
    let key = release_key().ok_or_else(|| Trouble::new(Problem::Signature, "this program has no key to check with"))?;
    let program =
        std::env::current_exe().map_err(|error| Trouble::of(Problem::Unknown, "finding this program", &error))?;
    if !program.parent().is_some_and(is_installed) {
        return Err(Trouble::new(Problem::NotInstalled, "the setup has not put this program here").into());
    }
    let (network, source) = (network()?, source());
    let offer = Offer::latest(&network, &source)?
        .ok_or_else(|| Trouble::new(Problem::Server, "the release has nothing for this computer"))?;
    let installation = Installation { network: &network, source: &source, offer: &offer, key: &key };
    installation.run(report).map_err(|trouble| Failure { news: Some(Box::new(offer.news.clone())), trouble })
}

fn network() -> Result<WinHttp, Trouble> {
    WinHttp::new().map_err(|error| Trouble::of(Problem::Unknown, "opening the network", &error))
}

#[cfg(not(feature = "testing"))]
fn source() -> Source {
    Source::github()
}

#[cfg(feature = "testing")]
fn source() -> Source {
    Source::of_test()
}

struct Installation<'a> {
    network: &'a dyn Network,
    source: &'a Source,
    offer: &'a Offer,
    key: &'a ReleaseKey,
}

impl Installation<'_> {
    fn run(&self, report: &mut Report<impl Write>) -> Result<(), Trouble> {
        let news = &self.offer.news;
        if !self.offer.is_newer() {
            return Err(Trouble::new(Problem::Version, "the release is not newer than this version"));
        }
        report.progress(news, 0.0)?;
        // Without the signature there is no need to load anything large.
        let expected = signed_checksum(
            SETUP,
            &self.small_file(&self.offer.sums, 1 << 20)?,
            &self.small_file(&self.offer.signature, 1 << 10)?,
            self.key,
        )?;

        let workspace =
            Workspace::create().map_err(|error| Trouble::of(Problem::Unknown, "making a folder", &error))?;
        let free =
            workspace.free_space().map_err(|error| Trouble::of(Problem::Unknown, "measuring the disk", &error))?;
        if free < news.size * SPACE_PER_SETUP {
            return Err(Trouble::new(Problem::DiskSpace, format!("{free} bytes are free")));
        }
        // From here on the file is locked, until the setup has ended or this function returns.
        let mut setup = self.download(&workspace, report)?;
        let actual = setup.checksum().map_err(|error| Trouble::of(Problem::Unknown, "reading the setup", &error))?;
        if actual != expected {
            return Err(Trouble::new(Problem::Checksum, "the setup does not match its checksum"));
        }
        // Only now is there a reason to believe what the file says about itself.
        let version = setup.version().unwrap_or_default();
        if version != news.version || !is_newer(&version, VERSION) {
            return Err(Trouble::new(Problem::Version, format!("the setup is version {version}")));
        }
        report.say(&UpdateState::Installing { news: news.clone() })?;
        run(&setup)
    }

    fn small_file(&self, address: &str, limit: u64) -> Result<Vec<u8>, Trouble> {
        let address = self.source.place_of(address);
        let request = Request { limit, ..file_request(&address, Duration::from_secs(60)) };
        fetch_all(self.network, self.source, &request).map_err(|error| error.trouble(Problem::Download))
    }

    fn download(&self, workspace: &Workspace, report: &mut Report<impl Write>) -> Result<SetupFile, Trouble> {
        let trouble = |context: &'static str| move |error: io::Error| Trouble::of(Problem::Download, context, &error);
        let (news, address) = (&self.offer.news, self.source.place_of(&self.offer.setup));
        let mut download = Download::create(workspace.file(SETUP)).map_err(trouble("creating the setup"))?;
        let request = Request { limit: news.size, ..file_request(&address, Duration::from_secs(30 * 60)) };
        let mut received = 0;
        let result = fetch(self.network, self.source, &request, &mut |bytes| {
            download.write(bytes).map_err(trouble("writing the setup"))?;
            received += bytes.len() as u64;
            report.progress(news, received as f64 / news.size as f64)
        });
        // More than was announced is an error already.
        if result.map_err(|error| error.trouble(Problem::Download))? != news.size {
            return Err(FetchError::Incomplete.trouble(Problem::Download));
        }
        download.finish().map_err(trouble("opening the setup"))
    }
}

fn file_request(address: &str, patience: Duration) -> Request<'_> {
    Request { address, headers: "Accept: application/octet-stream", limit: 0, patience }
}

/// The setup shows nothing, asks nothing, and never restarts Windows.
fn wishes() -> String {
    let quietly = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART";
    #[cfg(feature = "testing")]
    if let Ok(log) = std::env::var("SCREENSHOT_SETUP_LOG") {
        return format!("{quietly} /LOG=\"{log}\"");
    }
    quietly.to_owned()
}

fn run(setup: &SetupFile) -> Result<(), Trouble> {
    let process = launch(setup.path(), &wishes()).map_err(|error| {
        let code = WIN32_ERROR(error.raw_os_error().unwrap_or_default() as u32);
        let is_blocked = matches!(
            code,
            ERROR_ACCESS_DISABLED_BY_POLICY
                | ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION
                | ERROR_VIRUS_DELETED
                | ERROR_VIRUS_INFECTED
        );
        Trouble::of(if is_blocked { Problem::Blocked } else { Problem::Unknown }, "starting the setup", &error)
    })?;
    match wait_for(&process) {
        Ok(0) => Ok(()),
        Ok(code) => Err(Trouble::new(Problem::Unknown, format!("the setup ended with {code}"))),
        Err(error) => Err(Trouble::of(Problem::Unknown, "waiting for the setup", &error)),
    }
}
