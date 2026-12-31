//! Gets a file from the network. The rules are here, and the system only does what cannot be done without it.

use std::fmt;
use std::io::{self, ErrorKind, Read};
use std::time::{Duration, Instant};

use super::address::Address;
use super::source::Source;
use crate::problem::{Problem, Trouble};

const MOST_REDIRECTS: usize = 5;

pub trait Network {
    /// Sends one request with these headers. Where the answer points to is not followed.
    fn ask(&self, address: &Address<'_>, headers: &str) -> Result<Answer<'_>, FetchError>;
}

pub struct Answer<'a> {
    pub status: u32,
    /// Where to look instead.
    pub location: Option<String>,
    /// What the server says about it, if it does.
    pub length: Option<u64>,
    pub body: Box<dyn Read + 'a>,
}

impl fmt::Debug for Answer<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Answer").field("status", &self.status).finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    pub address: &'a str,
    /// One on each line.
    pub headers: &'a str,
    /// The first byte beyond this ends it.
    pub limit: u64,
    /// For everything together.
    pub patience: Duration,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FetchError {
    Offline,
    Status(u32),
    /// An address outside the allowed ones, whether asked for or redirected to.
    Forbidden,
    TooLarge,
    /// The server has hung up before the end.
    Incomplete,
    TimedOut,
    /// The system has a number for it.
    Broken(i32),
    /// Whoever wanted the bytes had a problem with them.
    Stopped(Trouble),
}

impl From<io::Error> for FetchError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            ErrorKind::NetworkUnreachable => Self::Offline,
            ErrorKind::TimedOut => Self::TimedOut,
            ErrorKind::UnexpectedEof => Self::Incomplete,
            _ => Self::Broken(error.raw_os_error().unwrap_or_default()),
        }
    }
}

impl FetchError {
    /// `otherwise` says what was being fetched.
    pub fn trouble(self, otherwise: Problem) -> Trouble {
        let (problem, detail) = match self {
            Self::Stopped(trouble) => return trouble,
            Self::Offline => (Problem::Offline, "the server cannot be found".to_owned()),
            Self::Status(status) => (otherwise, format!("the server answers {status}")),
            Self::Forbidden => (otherwise, "the server points to an address that is not allowed".to_owned()),
            Self::TooLarge => (otherwise, "the answer is larger than announced".to_owned()),
            Self::Incomplete => (otherwise, "the answer ended early".to_owned()),
            Self::TimedOut => (otherwise, "the server takes too long".to_owned()),
            Self::Broken(code) => (otherwise, format!("the connection broke, error {code}")),
        };
        Trouble::new(problem, detail)
    }
}

/// `take` gets the bytes as they arrive. The answer is how many there were.
pub fn fetch(
    network: &dyn Network,
    source: &Source,
    request: &Request<'_>,
    take: &mut dyn FnMut(&[u8]) -> Result<(), Trouble>,
) -> Result<u64, FetchError> {
    let deadline = Instant::now() + request.patience;
    let mut address = request.address.to_owned();
    for _ in 0..=MOST_REDIRECTS {
        if !source.permits(&address) {
            return Err(FetchError::Forbidden);
        }
        let parts = Address::parse(&address).ok_or(FetchError::Forbidden)?;
        let answer = network.ask(&parts, request.headers)?;
        match answer.status {
            200 => return receive(answer, request.limit, deadline, take),
            // Without a host there is no telling whether the address is allowed, and GitHub always names one.
            301 | 302 | 303 | 307 | 308 => address = answer.location.ok_or(FetchError::Forbidden)?,
            status => return Err(FetchError::Status(status)),
        }
    }
    Err(FetchError::Forbidden)
}

fn receive(
    mut answer: Answer<'_>,
    limit: u64,
    deadline: Instant,
    take: &mut dyn FnMut(&[u8]) -> Result<(), Trouble>,
) -> Result<u64, FetchError> {
    if answer.length.is_some_and(|length| length > limit) {
        return Err(FetchError::TooLarge);
    }
    let mut buffer = vec![0; 1 << 16];
    let mut received = 0;
    loop {
        let count = answer.body.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        received += count as u64;
        if received > limit {
            return Err(FetchError::TooLarge);
        }
        if Instant::now() >= deadline {
            return Err(FetchError::TimedOut);
        }
        take(&buffer[..count]).map_err(FetchError::Stopped)?;
    }
    if answer.length.is_some_and(|length| length != received) { Err(FetchError::Incomplete) } else { Ok(received) }
}

/// A file that is small enough to keep.
pub fn fetch_all(network: &dyn Network, source: &Source, request: &Request<'_>) -> Result<Vec<u8>, FetchError> {
    let mut all = Vec::new();
    fetch(network, source, request, &mut |bytes| {
        all.extend_from_slice(bytes);
        Ok(())
    })?;
    Ok(all)
}

#[cfg(test)]
pub mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use super::*;

    /// Stands in for the servers of GitHub.
    #[derive(Debug, Default)]
    pub struct Servers {
        pub files: BTreeMap<String, Page>,
        /// Every address that was asked for.
        pub asked: RefCell<Vec<String>>,
    }

    #[derive(Debug, Clone)]
    pub enum Page {
        File(Vec<u8>),
        /// Says that there is more than what it sends.
        Broken(Vec<u8>),
        /// Does not say how much it is going to send.
        Silent(Vec<u8>),
        MovedTo(&'static str),
        Status(u32),
    }

    impl Servers {
        pub fn with(files: impl IntoIterator<Item = (&'static str, Page)>) -> Self {
            let files = files.into_iter().map(|(address, page)| (address.to_owned(), page)).collect();
            Self { files, asked: RefCell::default() }
        }
    }

    impl Network for Servers {
        fn ask(&self, address: &Address<'_>, _: &str) -> Result<Answer<'_>, FetchError> {
            let address = format!("https://{}{}", address.host, address.path);
            self.asked.borrow_mut().push(address.clone());
            let (status, location, length, body): (_, _, _, &[u8]) = match self.files.get(&address) {
                Some(Page::File(content)) => (200, None, Some(content.len() as u64), content.as_slice()),
                Some(Page::Broken(content)) => (200, None, Some(content.len() as u64 + 1), content.as_slice()),
                Some(Page::Silent(content)) => (200, None, None, content.as_slice()),
                Some(Page::MovedTo(location)) => (302, Some((*location).to_owned()), Some(0), &[]),
                Some(Page::Status(status)) => (*status, None, Some(0), &[]),
                None => (404, None, Some(0), &[]),
            };
            Ok(Answer { status, location, length, body: Box::new(body) })
        }
    }

    const FILE: &str = "https://github.com/zoefix/screenshot/releases/download/v1.2.0/file";
    const REAL_FILE: &str = "https://release-assets.githubusercontent.com/file?signature=a%2Fb";

    fn request(address: &str, limit: u64) -> Request<'_> {
        Request { address, headers: "", limit, patience: Duration::from_secs(60) }
    }

    fn get(servers: &Servers, limit: u64) -> Result<Vec<u8>, FetchError> {
        fetch_all(servers, &Source::github(), &request(FILE, limit))
    }

    #[test]
    fn follows_github_to_where_the_file_is() {
        let servers = Servers::with([(FILE, Page::MovedTo(REAL_FILE)), (REAL_FILE, Page::File(b"content".to_vec()))]);
        assert_eq!(get(&servers, 7).unwrap(), b"content");
        assert_eq!(*servers.asked.borrow(), [FILE, REAL_FILE]);
    }

    #[test]
    fn follows_nobody_else() {
        for elsewhere in [
            "https://example.com/file",
            "http://github.com/file",
            "https://github.com.example.com/file",
            "https://github.com@example.com/file",
            "//example.com/file",
            "/file",
            "",
        ] {
            let page = Page::File(b"content".to_vec());
            let servers = Servers::with([(FILE, Page::MovedTo(elsewhere)), (elsewhere, page)]);
            assert_eq!(get(&servers, 100), Err(FetchError::Forbidden), "{elsewhere}");
            // It must not even be asked.
            assert_eq!(*servers.asked.borrow(), [FILE], "{elsewhere}");
        }
        let servers = Servers::default();
        let forbidden = fetch_all(&servers, &Source::github(), &request("https://example.com/file", 100));
        assert_eq!(forbidden, Err(FetchError::Forbidden));
        assert!(servers.asked.borrow().is_empty());
    }

    #[test]
    fn does_not_go_round_in_circles() {
        let servers = Servers::with([(FILE, Page::MovedTo(FILE))]);
        assert_eq!(get(&servers, 100), Err(FetchError::Forbidden));
        assert_eq!(servers.asked.borrow().len(), MOST_REDIRECTS + 1);
    }

    #[test]
    fn stops_at_the_first_byte_too_many() {
        let content = vec![7; 200_000];
        for page in [Page::File(content.clone()), Page::Silent(content.clone())] {
            let servers = Servers::with([(FILE, page)]);
            assert_eq!(get(&servers, 199_999), Err(FetchError::TooLarge));
            assert_eq!(get(&servers, 200_000).unwrap(), content);
        }
        // What was announced is refused before anything of it has arrived.
        let servers = Servers::with([(FILE, Page::File(content))]);
        let mut taken = 0;
        let result = fetch(&servers, &Source::github(), &request(FILE, 10), &mut |bytes| {
            taken += bytes.len();
            Ok(())
        });
        assert_eq!((result, taken), (Err(FetchError::TooLarge), 0));
    }

    #[test]
    fn notices_a_connection_that_ends_early() {
        let servers = Servers::with([(FILE, Page::Broken(b"conte".to_vec()))]);
        assert_eq!(get(&servers, 100), Err(FetchError::Incomplete));
    }

    #[test]
    fn passes_on_what_the_server_says() {
        assert_eq!(get(&Servers::default(), 100), Err(FetchError::Status(404)));
        let servers = Servers::with([(FILE, Page::Status(403))]);
        assert_eq!(get(&servers, 100), Err(FetchError::Status(403)));
    }

    #[test]
    fn does_not_wait_for_ever() {
        let servers = Servers::with([(FILE, Page::File(b"content".to_vec()))]);
        let request = Request { patience: Duration::ZERO, ..request(FILE, 100) };
        assert_eq!(fetch_all(&servers, &Source::github(), &request), Err(FetchError::TimedOut));
    }

    #[test]
    fn stops_when_the_bytes_cannot_be_kept() {
        let servers = Servers::with([(FILE, Page::File(b"content".to_vec()))]);
        let trouble = Trouble::new(Problem::DiskSpace, "full");
        let result = fetch(&servers, &Source::github(), &request(FILE, 100), &mut |_| Err(trouble.clone()));
        assert_eq!(result.unwrap_err().trouble(Problem::Download), trouble);
    }
}
