//! One Crumpet Market at a time.
//!
//! With the store kept in the system tray, opening it again from the app menu must
//! bring back the one that is running, not start a second. The first to start listens
//! on a port of this machine's own (127.0.0.1, which nothing outside the machine can
//! reach) and writes the port's number beside its cache; a later start finds the
//! number, says what it was asked to do, and leaves.
//!
//! What can be said is small and harmless: show the window, open an app's page, go to
//! one of the store's own pages, or search. Anything else is ignored. Only a start by the same person can say it: the
//! note also holds a secret word, in a file only they can read, which the running
//! store must hear before it listens. [Other people's programs on a shared computer
//! can reach the port, but not the note.]

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::time::Duration;

const HELLO: &str = "crumpet-market 1 ";
const HEARD: &str = "crumpet-market ok";
/// The longest message, in bytes: a magnet link with a few dozen trackers is some
/// thousands. What is heard has room for the greeting and the word before it.
const LONGEST: usize = 16 * 1024;

/// Whether this start is the one that stays.
pub enum Claim {
    /// Nothing was running: this one listens for the next.
    First(Listening),
    /// Another is running and has been told; this one has nothing left to do.
    Second,
}

/// Where the running store listens, and the word a later start must say.
pub struct Listening {
    listener: TcpListener,
    word: String,
}

/// A word nobody can guess: two random numbers of the standard library's.
fn secret_word() -> String {
    use std::hash::{BuildHasher, Hasher};
    (0..2)
        .map(|_| {
            let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
            hasher.write_u128(
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()),
            );
            format!("{:016x}", hasher.finish())
        })
        .collect()
}

/// Write the note, private to the person from the moment it exists.
fn write_note(note: &Path, text: &str) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(note)?;
    // One written by an earlier version may be readable by others: made private.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(text.as_bytes())
}

/// The file that says where the running store listens.
pub fn note(cache: &Path) -> std::path::PathBuf {
    cache.join("instance")
}

/// Tell the running store `message`, or become the running store.
pub fn claim(cache: &Path, message: &str) -> Claim {
    let note = note(cache);
    // "port word"
    let said = std::fs::read_to_string(&note).unwrap_or_default();
    let mut parts = said.split_whitespace();
    let port = parts.next().and_then(|port| port.parse::<u16>().ok());
    let word = parts.next().unwrap_or("").to_string();
    if port.is_some_and(|port| tell(port, &word, message)) {
        return Claim::Second;
    }
    // Nobody answered (or something else has that port now): this is the first.
    let word = secret_word();
    match TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) {
        Ok(listener) => {
            if let Ok(address) = listener.local_addr() {
                let _ = std::fs::create_dir_all(cache);
                let _ = write_note(&note, &format!("{} {word}", address.port()));
            }
            Claim::First(Listening { listener, word })
        }
        // No way to listen: start anyway, as before there was any of this.
        Err(_) => match TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) {
            Ok(listener) => Claim::First(Listening { listener, word }),
            Err(_) => Claim::Second,
        },
    }
}

fn tell(port: u16, word: &str, message: &str) -> bool {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let Ok(mut stream) = TcpStream::connect_timeout(&address, Duration::from_millis(400)) else { return false };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
    let mut line = String::new();
    for c in message.chars().filter(|c| !c.is_control()) {
        if line.len() + c.len_utf8() > LONGEST {
            break;
        }
        line.push(c);
    }
    if stream.write_all(format!("{HELLO}{word} {line}\n").as_bytes()).is_err() {
        return false;
    }
    let mut answer = String::new();
    let _ = BufReader::new(stream).read_line(&mut answer);
    answer.trim() == HEARD
}

/// Hear what later starts say, for as long as the program runs. To be called straight
/// after [`claim`], before the window is made: what is said meanwhile waits in the
/// answer. (On a slow device the window takes longer than a second start waits for its
/// answer, and there were two stores.)
pub fn listen(listening: Listening) -> std::sync::mpsc::Receiver<String> {
    let Listening { listener, word } = listening;
    let (said, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
            let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
            let mut line = String::new();
            let mut reader = BufReader::new(std::io::Read::take(&stream, LONGEST as u64 + 1024));
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            // Only another Crumpet Market of the same person's says this; whatever else knocks
            // gets no answer.
            let Some(rest) = line.trim_end().strip_prefix(HELLO) else { continue };
            let Some(message) = rest.strip_prefix(word.as_str()).and_then(|rest| rest.strip_prefix(' ')) else {
                continue;
            };
            let mut stream = &stream;
            if stream.write_all(format!("{HEARD}\n").as_bytes()).is_ok() {
                let _ = said.send(message.to_string());
            }
        }
    });
    heard
}

/// What a later start says to the one that is running: open this, search for that, go
/// to that page (a number of `Store.page`, said by its name), or only show the window.
/// (A store from before pages were said hears a message it does not know, and only
/// shows its window, as it would have.)
pub fn message(open: Option<&str>, search: Option<&str>, page: Option<i32>) -> String {
    match (open, search, page.and_then(crate::options::page_name)) {
        (Some(target), _, _) => format!("open {target}"),
        (None, Some(query), _) => format!("search {query}"),
        (None, None, Some(page)) => format!("page {page}"),
        (None, None, None) => "show".to_string(),
    }
}

/// The same, with the token the launcher gave this start (Wayland's
/// `XDG_ACTIVATION_TOKEN`; the startup id of older desktops), where it gave one. The
/// one that is running needs it: a window may only come to the front on the word of
/// whatever the person just pressed, and a launcher goes on showing "starting" until
/// somebody presents the token it handed out. (A Plasma Bigscreen did so for good:
/// the second start left, the running store could not raise itself, and the token
/// went unused.) A store from before this hears a message it does not know, and
/// only shows its window, as it would have.
pub fn with_token(message: &str, token: Option<&str>) -> String {
    let token: String = token.unwrap_or_default().chars().filter(|c| c.is_ascii_graphic()).take(200).collect();
    if token.is_empty() {
        return message.to_string();
    }
    format!("token {token} {message}")
}

/// The token a later start passed, and the rest of what it said.
pub fn token_of(message: &str) -> (Option<&str>, &str) {
    match message.strip_prefix("token ").and_then(|rest| rest.split_once(' ')) {
        Some((token, rest)) => (Some(token), rest),
        None => (None, message),
    }
}

/// Does this desktop show tray icons at all? Where it does not (GNOME without its
/// extension), a store "in the tray" would be running with no way to reach it.
pub fn has_a_tray() -> bool {
    if !cfg!(target_os = "linux") {
        return cfg!(any(windows, target_os = "macos"));
    }
    use std::process::{Command, Stdio};
    let owned = |name: &str| {
        Command::new("dbus-send")
            .args([
                "--session",
                "--dest=org.freedesktop.DBus",
                "--type=method_call",
                "--print-reply",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus.NameHasOwner",
                &format!("string:{name}"),
            ])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .is_ok_and(|said| String::from_utf8_lossy(&said.stdout).contains("boolean true"))
    };
    owned("org.kde.StatusNotifierWatcher") || owned("org.freedesktop.StatusNotifierWatcher")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is passed on arrives whole, however long: a magnet link with every tracker
    /// its page names, a file deep in folders whose names take several bytes a letter.
    #[test]
    fn a_long_link_or_path_arrives_whole() {
        let cache = std::env::temp_dir().join(format!("bilby-long-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        let Claim::First(listener) = claim(&cache, "show") else { panic!("nothing was running") };
        let heard = listen(listener);
        let trackers: String = (0..60).map(|n| format!("&tr=udp%3A%2F%2Ftracker{n}.example.org%3A6969")).collect();
        let magnet = format!("open magnet:?xt=urn:btih:{}{trackers}", "ab12".repeat(10));
        let path = format!("open /home/me/{}/写真.torrent", "とても長い名前のフォルダー/".repeat(50));
        for message in [magnet, path] {
            assert!(message.len() > 1_400);
            assert!(matches!(claim(&cache, &message), Claim::Second));
            assert_eq!(heard.recv_timeout(Duration::from_secs(5)).unwrap(), message);
        }
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn a_second_start_passes_on_the_launchers_token() {
        let said = with_token(&message(Some("github:a/b"), None, None), Some("kwin-42 \u{7}x"));
        assert_eq!(said, "token kwin-42x open github:a/b");
        assert_eq!(token_of(&said), (Some("kwin-42x"), "open github:a/b"));
        // Started from a terminal, there is none; and nothing is made of a search
        // for the word.
        assert_eq!(with_token("show", None), "show");
        assert_eq!(token_of("show"), (None, "show"));
        assert_eq!(token_of("search token gesture"), (None, "search token gesture"));
    }

    #[test]
    fn a_second_start_says_which_page_it_was_asked_for() {
        assert_eq!(message(None, None, Some(0)), "page discover");
        assert_eq!(message(None, None, Some(2)), "page library");
        assert_eq!(message(None, None, None), "show");
        // An app or a search says more than a page does.
        assert_eq!(message(None, Some("vlc"), Some(1)), "search vlc");
        assert_eq!(message(Some("github:a/b"), None, Some(0)), "open github:a/b");
    }

    #[test]
    fn a_second_start_tells_the_first_and_leaves() {
        let cache = std::env::temp_dir().join(format!("bilby-instance-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        let Claim::First(listener) = claim(&cache, "show") else { panic!("nothing was running") };
        // Nothing has asked for what is said yet, as while the first is still starting:
        // the second is answered all the same, and it is not lost.
        let heard = listen(listener);
        assert!(matches!(claim(&cache, "open github:kestrel-sh/kestrel"), Claim::Second));
        assert_eq!(heard.recv_timeout(Duration::from_secs(5)).unwrap(), "open github:kestrel-sh/kestrel");
        // The note is the person's alone, and without its word nothing is heard.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(note(&cache)).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let port: u16 =
            std::fs::read_to_string(note(&cache)).unwrap().split_whitespace().next().unwrap().parse().unwrap();
        assert!(!tell(port, "guessed", "open github:evil/evil"));
        assert!(heard.recv_timeout(Duration::from_millis(500)).is_err(), "nothing heard without the word");

        // A note left by a store that is gone, or pointing at something that is not
        // Crumpet Market, does not stop the next one starting.
        let other = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        std::fs::write(note(&cache), other.local_addr().unwrap().port().to_string()).unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = other.accept() {
                let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
            }
        });
        assert!(matches!(claim(&cache, "show"), Claim::First(_)));
        std::fs::write(note(&cache), "not a number").unwrap();
        assert!(matches!(claim(&cache, "show"), Claim::First(_)));
        let _ = std::fs::remove_dir_all(&cache);
    }
}
