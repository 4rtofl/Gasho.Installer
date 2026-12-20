// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! What the tests share: a folder of each test's own, and programs written there that stand in for ssh.
// Each test file takes what it needs of this module.
#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;

/// An empty folder for one test, in the system's temporary folder.
pub fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gasho-installer-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes `text` at `path` as a program: a shell script.
#[cfg(unix)]
pub fn program(path: &std::path::Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}
