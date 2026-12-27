//! How many things a build script may do at once. `make` and the crate `cc` ask a jobserver, whose place cargo tells in
//! `CARGO_MAKEFLAGS`: a pipe with a byte for each job beside the first, to be taken and put back. The one of the cargo
//! that a plan was made with is gone when the plan is compiled, and then `make` does one thing after the other.
use std::io::Write;
use std::os::fd::AsRawFd;
use std::sync::OnceLock;

extern "C" {
    fn fcntl(f: i32, what: i32, ...) -> i32;
}
const SET_FLAGS: i32 = 2;

/// What `CARGO_MAKEFLAGS` says for this process, with room for `most` jobs in all its scripts together, besides one in
/// each. `None` if the system has no pipe for that: then the scripts go without.
pub fn flags(most: usize) -> Option<&'static str> {
    static FLAGS: OnceLock<Option<String>> = OnceLock::new();
    let make = || {
        let (from, mut to) = std::io::pipe().ok()?;
        // It has room for 4096 bytes at least.
        to.write_all(&vec![b'+'; most.saturating_sub(1).min(1024)]).ok()?;
        let (read, write) = (from.as_raw_fd(), to.as_raw_fd());
        // SAFETY: both are open; without flags they stay so in the programs that are started.
        if unsafe { fcntl(read, SET_FLAGS, 0) | fcntl(write, SET_FLAGS, 0) } != 0 {
            return None;
        }
        // For as long as this process lives.
        std::mem::forget((from, to));
        Some(format!("-j --jobserver-fds={read},{write} --jobserver-auth={read},{write}"))
    };
    FLAGS.get_or_init(make).as_deref()
}
