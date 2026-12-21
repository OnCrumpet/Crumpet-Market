//! Starting again after a file Crumpet Market was reading was cut short under it.
//!
//! The fonts are read straight from their files on disk (mapped into memory). A system
//! update on a disk that fills writes those files over in place, and one cut to
//! nothing takes the pages Crumpet Market was reading away: the next glyph drawn ends
//! the program at once (SIGBUS), with no word, while the update goes on in the
//! background (C05b). Mesa's shader cache does the same from the other side: it maps
//! `~/.cache/mesa_shader_cache/index` shared and writes into it, and on a full btrfs
//! disk the first page with no room behind it ends the program as well (retest 4,
//! CachyOS: at every start while the disk stayed full). Crumpet Market then starts
//! itself again, once, with Mesa's cache on disk turned off, and says why; the update
//! it was watching is seen to be going on as at any start.
//!
//! Mesa also writes that cache from its own worker threads, which block every signal:
//! a fault there ends the program before any handler can run (retest 4, Arch: in the
//! middle of an update, with no word). So Mesa's cache on disk is off from the start,
//! unless the person set it themselves. It costs only a little time when the window
//! first draws: the few shaders are made again at each start. The programs Crumpet
//! Market starts get the cache back (a game without it stutters): the setting is
//! marked as Crumpet Market's own, and taken away from what it starts.
//! [Written to POSIX's own rules for what a signal handler may call. Run on CachyOS
//! with a full disk: without the cache it starts and draws, and the restart works.]

use crumpet_fetch_install::install::{CACHE_OFF, CACHE_OFF_MARK};
use std::ffi::CString;
use std::sync::OnceLock;

/// The program, its arguments and its environment with the mark added, made ready
/// before anything can go wrong: in a signal handler nothing may be allocated.
struct Again {
    program: CString,
    args: Vec<CString>,
    env: Vec<CString>,
    args_ptrs: Vec<*const libc::c_char>,
    env_ptrs: Vec<*const libc::c_char>,
}

// (Only read, from the handler, after it is made.)
unsafe impl Send for Again {}
unsafe impl Sync for Again {}

static AGAIN: OnceLock<Again> = OnceLock::new();

/// The environment's mark of a start after such a crash.
pub const MARK: &str = "CRUMPET_STARTED_AGAIN"; // (not shown)

/// Watch for it. A second one after starting again ends it with a line on the
/// terminal: a file that is still short would only end it again.
pub fn guard() {
    // Before any thread is started (it is the first thing main does), so the
    // environment is changed while nothing else can read it.
    // (Marked already when an earlier Crumpet Market started this one: still its own.)
    let marked = std::env::var_os(CACHE_OFF_MARK).is_some();
    if marked || CACHE_OFF.iter().all(|key| std::env::var_os(key).is_none()) {
        for key in CACHE_OFF {
            std::env::set_var(key, "true");
        }
        std::env::set_var(CACHE_OFF_MARK, "1");
    }
    // execve from the handler keeps the signal mask, in which SIGBUS is blocked while
    // its handler runs: a second one in the new program then ended it with no word,
    // the kernel's default for a fault that is blocked. Unblocked first, every time.
    // SAFETY: a plain call on this thread's own mask, with a set made here.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGBUS);
        libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
    }
    let again = std::env::var_os(MARK).is_some();
    if !again {
        let Ok(program) = std::fs::read_link("/proc/self/exe") else { return };
        let Ok(program) = CString::new(program.as_os_str().as_encoded_bytes()) else { return };
        let args: Vec<CString> =
            std::env::args_os().filter_map(|arg| CString::new(arg.as_encoded_bytes()).ok()).collect();
        let mut env: Vec<CString> = std::env::vars_os()
            .filter(|(key, _)| key != CACHE_OFF_MARK && !CACHE_OFF.iter().any(|off| key == off))
            .filter_map(|(key, value)| {
                let mut pair = key.as_encoded_bytes().to_vec();
                pair.push(b'=');
                pair.extend_from_slice(value.as_encoded_bytes());
                CString::new(pair).ok()
            })
            .collect();
        env.extend(CString::new(format!("{MARK}=1")).ok());
        // Mesa's shader cache on disk is only a cache: without it, nothing is written
        // into a mapped file (its older name too, for older Mesa).
        env.extend(CString::new("MESA_SHADER_CACHE_DISABLE=true").ok());
        env.extend(CString::new("MESA_GLSL_CACHE_DISABLE=true").ok());
        // Turned off by Crumpet Market even where the person had set it: what it starts
        // gets the cache back.
        env.extend(CString::new(format!("{CACHE_OFF_MARK}=1")).ok());
        let mut args_ptrs: Vec<*const libc::c_char> = args.iter().map(|a| a.as_ptr()).collect();
        args_ptrs.push(std::ptr::null());
        let mut env_ptrs: Vec<*const libc::c_char> = env.iter().map(|e| e.as_ptr()).collect();
        env_ptrs.push(std::ptr::null());
        let _ = AGAIN.set(Again { program, args, env, args_ptrs, env_ptrs });
    }
    // SAFETY: the handler calls only execve, write and _exit, which POSIX lets a
    // signal handler call, and reads what was made above and is never changed.
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = on_sigbus as *const () as usize;
        action.sa_flags = libc::SA_RESETHAND;
        libc::sigemptyset(&mut action.sa_mask);
        libc::sigaction(libc::SIGBUS, &action, std::ptr::null_mut());
    }
}

extern "C" fn on_sigbus(_: libc::c_int) {
    const SAID: &[u8] = b"crumpet-market: a file it was reading was cut short (a full disk?); starting again\n"; // (not shown)
    const ENDED: &[u8] =
        b"crumpet-market: a file it reads is cut short (a full disk?); free some room and start it again\n"; // (not shown)
                                                                                                             // SAFETY: see `guard`.
    unsafe {
        if let Some(again) = AGAIN.get() {
            libc::write(2, SAID.as_ptr().cast(), SAID.len());
            let _ = (&again.args, &again.env);
            libc::execve(again.program.as_ptr(), again.args_ptrs.as_ptr(), again.env_ptrs.as_ptr());
        }
        libc::write(2, ENDED.as_ptr().cast(), ENDED.len());
        libc::_exit(70);
    }
}
