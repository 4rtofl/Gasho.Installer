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

/// Writes `text` at `path` as a program: a shell script. A child writes it, never this process: a file this process
/// had open for writing stays open in a child another test forks meanwhile until that child execs, and running the
/// program then fails with ETXTBSY.
#[cfg(unix)]
pub fn program(path: &std::path::Path, text: &str) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("sh")
        .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "sh"])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success(), "{} was not written", path.display());
}
