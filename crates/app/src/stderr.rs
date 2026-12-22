//! Going on when nobody reads what Crumpet Market prints any more.
//!
//! What it prints as errors goes to whatever started it: a terminal, a log, or, after
//! an update, the older Crumpet Market, through a pipe. When that one closes, the pipe
//! has no reader, and the next word printed ends the program: `eprintln!` takes a
//! failed write for a bug, in Crumpet Market's own code and in the toolkit's alike.
//! "Restart Crumpet Market now" ended with nothing on screen that way, wherever the new
//! window took longer to come than the old one to go. (0.10.3 and older start the new
//! one so, whatever the newer one's own way of starting is: it has to stand it.)
//!
//! So it holds a reading end of that pipe itself: a pipe with a reader never fails a
//! write. It reads nothing from it, for that would be taken from whoever does read;
//! only when the pipe is full and stays so, and a write would wait for ever, is
//! `/dev/null` put in its place.
//! (Only on Linux: nowhere else does it start its own newer copy this way.)

use std::fs::File;
use std::io::{Error, ErrorKind, Read};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::OpenOptionsExt;
use std::time::Duration;

/// Keep a reader for the error output, where that is a pipe.
pub fn guard() {
    let Some(reader) = reader_of(libc::STDERR_FILENO) else { return };
    let reader = std::sync::Arc::new(reader);
    let watched = reader.clone();
    let watching = std::thread::Builder::new()
        .name("stderr".into())
        .spawn(move || until_it_stays_full(libc::STDERR_FILENO, &watched, Duration::from_secs(5)));
    if watching.is_err() {
        // Nobody watches whether it fills: still better held than not.
        std::mem::forget(reader);
    }
}

/// A reading end of the pipe `fd` writes to. None where it is no pipe.
fn reader_of(fd: RawFd) -> Option<File> {
    // SAFETY: `stat` is plain data that fstat fills in, read only where it says it did.
    let is_a_pipe = unsafe {
        let mut stat: libc::stat = std::mem::zeroed();
        libc::fstat(fd, &mut stat) == 0 && stat.st_mode & libc::S_IFMT == libc::S_IFIFO
    };
    // (Not waiting is this end's own setting: the writing end stays as it was. Not
    // passed on to programs started from here: File closes itself for those.)
    let mut options = File::options();
    options.read(true).custom_flags(libc::O_NONBLOCK);
    is_a_pipe.then(|| options.open(format!("/proc/self/fd/{fd}")).ok()).flatten()
}

/// Wait until the pipe is full and stays so, then put `/dev/null` in the place of `fd`.
/// Asleep while nothing is printed, or what is printed is read; otherwise it looks
/// `every` so often, and more often while it is full. (Full, not "so many bytes": a pipe
/// may hold as little as 4 KiB. And more than once: a reader may only be slow.)
fn until_it_stays_full(fd: RawFd, mut reader: &File, every: Duration) {
    let mut full = 0;
    while full < 4 && something_to_read(reader) {
        std::thread::sleep(if full == 0 { every } else { every / 10 });
        full = if is_full(fd) { full + 1 } else { 0 };
    }
    let Ok(nothing) = File::options().write(true).open("/dev/null") else { return };
    // SAFETY: a plain call; it changes what `fd` is in one step.
    unsafe { libc::dup2(nothing.as_raw_fd(), fd) };
    // A write already waiting for room in the pipe goes on there: it is given room, and
    // a reader, until the last one that writes to it is done.
    let mut chunk = [0; 4096];
    while something_to_read(reader) {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Err(e) if !matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => break,
            _ => {}
        }
    }
}

/// Would a write to `fd` have to wait?
fn is_full(fd: RawFd) -> bool {
    let mut wanted = libc::pollfd { fd, events: libc::POLLOUT, revents: 0 };
    // SAFETY: one pollfd, for the length of the call, which does not wait.
    unsafe { libc::poll(&mut wanted, 1, 0) == 0 }
}

/// Asleep until there is something to read, or nobody writes any more.
fn something_to_read(reader: &File) -> bool {
    let mut wanted = libc::pollfd { fd: reader.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    loop {
        // SAFETY: one pollfd, for the length of the call; `reader` is open meanwhile.
        if unsafe { libc::poll(&mut wanted, 1, -1) } >= 0 {
            return true;
        }
        if Error::last_os_error().kind() != ErrorKind::Interrupted {
            return false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::os::fd::FromRawFd;

    fn pipe() -> (File, File) {
        let mut ends = [0; 2];
        // SAFETY: two new descriptors, each owned by one File from here on.
        unsafe {
            assert_eq!(libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC), 0);
            (File::from_raw_fd(ends[0]), File::from_raw_fd(ends[1]))
        }
    }

    #[test]
    fn printing_goes_on_when_the_reader_is_gone() {
        let (mut first, mut writer) = pipe();
        let nothing = File::open("/dev/null").unwrap();
        assert!(reader_of(writer.as_raw_fd()).is_some() && reader_of(nothing.as_raw_fd()).is_none());
        let reader = reader_of(writer.as_raw_fd()).unwrap();
        // What is printed still reaches whoever reads it.
        writer.write_all(b"word").unwrap();
        let mut said = [0; 4];
        first.read_exact(&mut said).unwrap();
        assert_eq!(&said, b"word");
        // The one that read it goes: not one write fails, and none waits for ever, however
        // little the pipe holds.
        let fd = writer.as_raw_fd();
        // SAFETY: a plain call on a pipe of this test's own.
        assert!(unsafe { libc::fcntl(fd, libc::F_SETPIPE_SZ, 4096) } > 0);
        let watching = std::thread::spawn(move || until_it_stays_full(fd, &reader, Duration::from_millis(50)));
        drop(first);
        for _ in 0..200 {
            writer.write_all(&[b'a'; 1024]).unwrap();
        }
        // (It ends by itself: `/dev/null` took the place of the last writing end.)
        watching.join().unwrap();
        assert!(reader_of(writer.as_raw_fd()).is_none());
        writer.write_all(b"on").unwrap();
    }
}
