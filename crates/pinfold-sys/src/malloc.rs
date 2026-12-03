//! The core's allocator setting on macOS (ADR-0054): libmalloc reads `MallocSpaceEfficient`
//! once, at start, and with it set returns freed small pages at once instead of keeping them.
//!
//! # Examples
//!
//! ```no_run
//! // First in the core's `main`, before any thread, socket or PTY.
//! if let Err(error) = pinfold_sys::malloc::space_efficient() {
//!     eprintln!("running with the default allocator: {error}");
//! }
//! ```

use std::env;
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::process::Command;

/// The variable libmalloc reads.
pub const VARIABLE: &str = "MallocSpaceEfficient";
/// The private marker the re-executed core finds: `-` if the caller had no [`VARIABLE`], else
/// `=` and the caller's value. The core removes it before anything starts, so no child sees it.
pub const MARKER: &str = "PINFOLD_CALLER_MALLOC";

/// What a starting core does, from its [`VARIABLE`] and [`MARKER`].
#[derive(Debug, PartialEq, Eq)]
enum Start {
    /// The caller already set `1`: nothing to do.
    Run,
    /// Re-executed: put the caller's value back, or remove the variable if `None`.
    Restore(Option<OsString>),
    /// Re-execute with `1`, the marker holding this.
    Exec(OsString),
}

fn start(variable: Option<&OsStr>, marker: Option<&OsStr>) -> Start {
    // A marker counts only beside the `1` it was set with; a caller's own is overwritten.
    if let (Some(marker), true) = (marker, variable == Some("1".as_ref())) {
        let value = marker.as_bytes().strip_prefix(b"=");
        return Start::Restore(value.map(|value| OsStr::from_bytes(value).to_owned()));
    }
    match variable {
        Some(value) if value == "1" => Start::Run,
        Some(value) => {
            let mut marker = OsString::from("=");
            marker.push(value);
            Start::Exec(marker)
        }
        None => Start::Exec("-".into()),
    }
}

/// On macOS, makes this process run with `MallocSpaceEfficient=1` while everything it starts
/// gets the caller's setting (ADR-0054). Unless the variable is already `1`, it re-executes
/// the same binary with the same arguments, and returns only if that fails. The re-executed
/// process restores the caller's environment and returns. Elsewhere it does nothing.
///
/// Call it first in `main`, before any thread starts, as it changes the environment.
///
/// # Errors
///
/// Returns the error if the binary cannot be found or re-executed; the process then runs on
/// with the default allocator.
pub fn space_efficient() -> io::Result<()> {
    if !cfg!(target_os = "macos") {
        return Ok(());
    }
    let variable = env::var_os(VARIABLE);
    match start(variable.as_deref(), env::var_os(MARKER).as_deref()) {
        Start::Run => Ok(()),
        Start::Restore(value) => {
            // SAFETY: the caller runs this first in `main`, before any thread starts, so no
            // other thread reads or writes the environment while it changes.
            unsafe {
                env::remove_var(MARKER);
                match value {
                    Some(value) => env::set_var(VARIABLE, value),
                    None => env::remove_var(VARIABLE),
                }
            }
            Ok(())
        }
        Start::Exec(marker) => {
            let mut args = env::args_os();
            let mut command = Command::new(env::current_exe()?);
            if let Some(name) = args.next() {
                command.arg0(name);
            }
            Err(command
                .args(args)
                .env(VARIABLE, "1")
                .env(MARKER, marker)
                .exec())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_caller_without_the_variable_is_re_executed_and_restored_without_it() {
        assert_eq!(start(None, None), Start::Exec("-".into()));
        assert_eq!(
            start(Some("1".as_ref()), Some("-".as_ref())),
            Start::Restore(None)
        );
    }

    #[test]
    fn a_callers_own_value_comes_back_even_if_empty() {
        assert_eq!(start(Some("0".as_ref()), None), Start::Exec("=0".into()));
        assert_eq!(
            start(Some("1".as_ref()), Some("=0".as_ref())),
            Start::Restore(Some("0".into()))
        );
        assert_eq!(start(Some("".as_ref()), None), Start::Exec("=".into()));
        assert_eq!(
            start(Some("1".as_ref()), Some("=".as_ref())),
            Start::Restore(Some("".into()))
        );
    }

    #[test]
    fn a_callers_stray_marker_is_not_taken_for_a_re_execution() {
        assert_eq!(start(None, Some("=0".as_ref())), Start::Exec("-".into()));
        assert_eq!(
            start(Some("0".as_ref()), Some("-".as_ref())),
            Start::Exec("=0".into())
        );
    }

    #[test]
    fn a_caller_that_set_one_is_not_re_executed() {
        assert_eq!(start(Some("1".as_ref()), None), Start::Run);
    }
}
