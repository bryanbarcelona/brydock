//! Where games cannot be installed. The catalogue offers none here; these answer
//! the interface truthfully should one be asked about.

use std::path::PathBuf;

use crate::apps::Progress;
use crate::catalog::Game;

const WINDOWS_ONLY: &str = "This game runs on Windows only";

pub fn install(_: &Game, _: &(dyn Fn(Progress) + Sync)) -> Result<String, String> {
    Err(WINDOWS_ONLY.into())
}

pub fn installed(_: &str) -> Option<(String, PathBuf)> {
    None
}

pub fn unfinished(_: &str) -> bool {
    false
}

pub fn launch(_: &str) -> Result<(), String> {
    Err(WINDOWS_ONLY.into())
}

pub fn uninstall(_: &str, _: bool) -> Result<(), String> {
    Err(WINDOWS_ONLY.into())
}

pub fn uninstall_here() -> Result<(), String> {
    Err(WINDOWS_ONLY.into())
}
