use std::env;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(4);
/// For one of the addresses that a name stands for.
const DOOR: Duration = Duration::from_secs(3);

/// Finds out in the background whether a server can be reached, to tell "no network" from "no answer". Only opens a
/// connection; nothing is sent. There is one answer, and only one.
pub(crate) fn reach(host: &'static str) -> Receiver<bool> {
    // With a proxy, that is what would have to be asked, and it is not ours to talk to.
    within(PATIENCE, move || proxy() || direct(host))
}

/// Looking up a name has no time limit of its own.
pub(crate) fn within(patience: Duration, look: impl FnOnce() -> bool + Send + 'static) -> Receiver<bool> {
    let (found, wait) = mpsc::channel();
    let (send, get) = mpsc::channel();
    thread::spawn(move || {
        let _ = found.send(look());
    });
    thread::spawn(move || {
        let _ = send.send(wait.recv_timeout(patience).unwrap_or(false));
    });
    get
}

/// Tries all addresses at once: one that leads nowhere must not use up the time of the others.
fn direct(host: &str) -> bool {
    let Ok(all) = (host, 443).to_socket_addrs() else { return false };
    let (send, get) = mpsc::channel();
    for address in all.take(8) {
        let send = send.clone();
        thread::spawn(move || {
            let _ = send.send(TcpStream::connect_timeout(&address, DOOR).is_ok());
        });
    }
    drop(send);
    get.iter().any(|open| open)
}

fn proxy() -> bool {
    let names = ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"];
    names.iter().any(|name| env::var_os(name).is_some()) || system_proxy()
}

#[cfg(target_os = "macos")]
fn system_proxy() -> bool {
    use std::process::Command;
    let settings = Command::new("/usr/sbin/scutil").arg("--proxy").env_clear().output();
    settings.is_ok_and(|settings| in_use(&String::from_utf8_lossy(&settings.stdout)))
}

#[cfg(not(target_os = "macos"))]
fn system_proxy() -> bool {
    false
}

/// Any kind of proxy counts, because an assistant may use another one than expected.
#[cfg(any(target_os = "macos", test))]
fn in_use(settings: &str) -> bool {
    let mut lines = settings.lines().filter_map(|line| line.split_once(':'));
    lines.any(|(name, value)| name.trim_end().ends_with("Enable") && value.trim() == "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOON: Duration = Duration::from_millis(60);

    #[test]
    fn a_yes_stays_a_yes() {
        let get = within(SOON, || true);
        assert_eq!(get.recv(), Ok(true));
        thread::sleep(2 * SOON);
        assert_eq!(get.try_recv(), Err(mpsc::TryRecvError::Disconnected), "nothing takes it back");
        assert_eq!(within(SOON, || false).recv(), Ok(false));
    }

    #[test]
    fn no_answer_is_a_no() {
        let slow = || {
            thread::sleep(20 * SOON);
            true
        };
        let get = within(SOON, slow);
        assert_eq!(get.recv(), Ok(false));
        assert!(get.recv().is_err());
    }

    #[test]
    fn a_proxy_of_the_system_is_seen() {
        let with = |name: &str, value: u8| {
            format!(
                "<dictionary> {{\n  ExceptionsList : <array> {{\n    0 : *.local\n  }}\n  FTPPassive : 1\n  {name} : {value}\n}}\n"
            )
        };
        for name in ["HTTPSEnable", "SOCKSEnable", "ProxyAutoConfigEnable"] {
            assert!(in_use(&with(name, 1)) && !in_use(&with(name, 0)), "{name}");
        }
        assert!(!in_use(&with("HTTPPort", 1)));
    }

    #[test]
    fn a_name_that_nobody_has() {
        assert!(!direct("nowhere.invalid"));
    }
}
