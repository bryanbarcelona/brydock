//! What differs between Windows, macOS and Linux when installing an app.
//!
//! Each provides the same functions: `pick` chooses the release file to fetch,
//! `installed`, `install`, `start` and `remove` look after the app, `data_roots`
//! says where apps keep their data and `open` shows a link in the browser.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;
