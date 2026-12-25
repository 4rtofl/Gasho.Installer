// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! A terminal window on this computer, for 「ログインする」: Claude Code logs in at a terminal (it shows a URL to open
//! and reads the code the browser gives back), and the installer has none. On a machine, the terminal runs it over
//! `ssh -t`.

use std::io;
#[cfg(windows)]
use std::process::Command;
#[cfg(not(windows))]
use std::process::Stdio;

use crate::install::quote;
#[cfg(not(windows))]
use crate::ssh;
use crate::ssh::Ssh;

/// What the terminal runs: Claude Code at `claude` on this computer, or on `destination` over ssh, its path in quotes
/// for the machine's shell.
pub fn login_command(ssh: &Ssh, destination: Option<&str>, claude: &str) -> Vec<String> {
    let Some(destination) = destination else {
        return vec![claude.to_owned()];
    };
    let mut command = vec![ssh.program.display().to_string()];
    if let Some(config) = &ssh.config {
        command.extend(["-F".to_owned(), config.display().to_string()]);
    }
    command.extend(["-t".to_owned(), "--".to_owned(), destination.to_owned(), quote(claude)]);
    command
}

/// Opens a terminal that logs in to Claude Code at `claude`, on `destination` (this computer when `None`).
pub fn login(ssh: &Ssh, destination: Option<&str>, claude: &str) -> Result<(), String> {
    open(&login_command(ssh, destination, claude)).map_err(|e| format!("端末を開けません: {e}"))
}

/// Starts `program` and leaves it running, with a thread to reap it when it ends.
#[cfg(not(any(target_os = "macos", windows)))]
fn start(program: &str, args: &[String]) -> io::Result<()> {
    let mut child = ssh::command(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// macOS: Terminal opens a `.command` file and runs it. The file is left in the temporary folder: Terminal reads it
/// after `open` returns.
#[cfg(target_os = "macos")]
fn open(command: &[String]) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static OPENED: AtomicUsize = AtomicUsize::new(0);
    let file = std::env::temp_dir().join(format!(
        "gasho-installer-login-{}-{}.command",
        std::process::id(),
        OPENED.fetch_add(1, Ordering::Relaxed)
    ));
    let words: Vec<String> = command.iter().map(|word| quote(word)).collect();
    std::fs::write(&file, format!("#!/bin/sh\nexec {}\n", words.join(" ")))?;
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700))?;
    let status = ssh::command("open")
        .args(["-a", "Terminal"])
        .arg(&file)
        .stdin(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("open -a Terminal が失敗しました"))
    }
}

/// Windows: `command` in a console of its own, started as it is, each word an argument. Its standard streams are left
/// unset, for the console's to be used: the installer, a program without a console, has none to hand on.
#[cfg(windows)]
pub fn console(command: &[String]) -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    let mut console = Command::new(&command[0]);
    console.args(&command[1..]).creation_flags(CREATE_NEW_CONSOLE);
    console
}

/// Windows: opens [`console`] and leaves it running, with a thread that waits for it to end.
#[cfg(windows)]
fn open(command: &[String]) -> io::Result<()> {
    let mut child = console(command).spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Linux and the others: the first of a desktop's terminals there is, each with what goes before the command it runs,
/// Debian's and Ubuntu's choice (`x-terminal-emulator`) first.
#[cfg(not(any(target_os = "macos", windows)))]
fn open(command: &[String]) -> io::Result<()> {
    const TERMINALS: &[(&str, &[&str])] = &[
        ("x-terminal-emulator", &["-e"]),
        ("gnome-terminal", &["--"]),
        ("konsole", &["-e"]),
        ("xfce4-terminal", &["-x"]),
        ("kitty", &[]),
        ("alacritty", &["-e"]),
        ("xterm", &["-e"]),
    ];
    for (terminal, before) in TERMINALS {
        let args: Vec<String> = before
            .iter()
            .map(|word| (*word).to_owned())
            .chain(command.iter().cloned())
            .collect();
        match start(terminal, &args) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("端末のアプリが見つかりません"))
}
