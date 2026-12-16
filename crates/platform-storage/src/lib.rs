//! Platform filesystem boundaries with explicit native semantics.
#![allow(clippy::missing_errors_doc)]
#[cfg(all(feature = "bonjour-diagnostics", any(windows, target_os = "macos")))]
pub mod discovery;
#[cfg(unix)]
pub mod unix;
#[cfg(windows)]
pub mod windows;

#[cfg(target_os = "macos")]
pub mod macos;
