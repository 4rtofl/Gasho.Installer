// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The system's `ssh` and `ssh-keygen`. ssh connects with the keys of ssh-agent and `~/.ssh/config`, and is never let
//! ask for a password or to trust a host key it has not seen (BatchMode): the installer has no terminal to ask in. And
//! this computer's sh, which runs this computer's work as ssh runs a machine's.
//!
//! The installer's work runs ssh through [`Ssh`] alone, which knows nothing of that work: the options are given in one
//! place, and a test puts an ssh of its own in [`Ssh::program`]. Only the login ([`crate::terminal`]) runs ssh besides,
//! in a terminal, where it can ask.

use std::ffi::OsStr;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};

/// The programs and the config the installer runs ssh with, and the sh it runs this computer's work with.
#[derive(Debug, Clone)]
pub struct Ssh {
    pub program: PathBuf,
    pub keygen: PathBuf,
    /// The config ssh reads (`-F`): `~/.ssh/config` when `None`.
    pub config: Option<PathBuf>,
    /// This computer's sh ([`Ssh::run_here`]).
    pub shell: PathBuf,
}

impl Default for Ssh {
    fn default() -> Self {
        Self {
            program: "ssh".into(),
            keygen: "ssh-keygen".into(),
            config: None,
            shell: "sh".into(),
        }
    }
}

/// What `ssh -G` says ssh would connect to for a destination.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resolved {
    pub user: String,
    pub hostname: String,
    pub port: u16,
    pub host_key_alias: Option<String>,
    /// `UserKnownHostsFile`: the user's known_hosts.
    pub user_known_hosts: Vec<PathBuf>,
    /// `GlobalKnownHostsFile`.
    pub global_known_hosts: Vec<PathBuf>,
}

impl Resolved {
    /// The text of `ssh -G`: a key in lower case and its value on each line, the files with `~` already expanded.
    pub fn parse(text: &str) -> Resolved {
        let mut resolved = Resolved {
            port: 22,
            ..Resolved::default()
        };
        let files = |value: &str| -> Vec<PathBuf> {
            value
                .split_whitespace()
                .filter(|file| *file != "none")
                .map(PathBuf::from)
                .collect()
        };
        for line in text.lines() {
            let Some((key, value)) = line.trim().split_once(' ') else {
                continue;
            };
            let value = value.trim();
            match key {
                "user" => resolved.user = value.to_owned(),
                "hostname" => resolved.hostname = value.to_owned(),
                "port" => resolved.port = value.parse().unwrap_or(22),
                "hostkeyalias" if value != "none" => resolved.host_key_alias = Some(value.to_owned()),
                "userknownhostsfile" => resolved.user_known_hosts = files(value),
                "globalknownhostsfile" => resolved.global_known_hosts = files(value),
                _ => {}
            }
        }
        resolved
    }

    /// The name ssh looks the host's key up by in known_hosts: `[name]:port` for a port other than 22.
    pub fn known_name(&self) -> String {
        let name = self.host_key_alias.as_deref().unwrap_or(&self.hostname);
        if self.port == 22 {
            name.to_owned()
        } else {
            format!("[{name}]:{}", self.port)
        }
    }
}

/// A command for `program`. On Windows, it opens no console window of its own: the installer has none to share.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

impl Ssh {
    fn ssh(&self) -> Command {
        let mut command = command(&self.program);
        if let Some(config) = &self.config {
            command.arg("-F").arg(config);
        }
        command
    }

    /// What ssh would connect to for `destination`, from its config: it connects to nothing.
    pub fn resolve(&self, destination: &str) -> Result<Resolved, String> {
        let output = self
            .ssh()
            .arg("-G")
            .arg("--")
            .arg(destination)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("ssh を起動できません: {e}"))?;
        if !output.status.success() {
            return Err(last_line(&output.stderr).unwrap_or_else(|| "ssh -G が失敗しました".to_owned()));
        }
        Ok(Resolved::parse(&String::from_utf8_lossy(&output.stdout)))
    }

    /// Whether the host's key is in a known_hosts of `resolved`'s: ssh has connected to it before.
    pub fn is_known(&self, resolved: &Resolved) -> bool {
        let name = resolved.known_name();
        resolved
            .user_known_hosts
            .iter()
            .chain(&resolved.global_known_hosts)
            .filter(|file| file.is_file())
            .any(|file| {
                command(&self.keygen)
                    .arg("-F")
                    .arg(&name)
                    .arg("-f")
                    .arg(file)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .is_ok_and(|status| status.success())
            })
    }

    /// Runs `script` with sh on `destination`, given on its standard input.
    pub fn run(&self, destination: &str, script: &str) -> Result<Output, String> {
        self.run_with_options(&[], destination, script)
    }

    /// [`Ssh::run`] over IPv4 alone, on a connection of its own: one that ControlMaster shares may be over IPv6.
    pub fn run_over_ipv4(&self, destination: &str, script: &str) -> Result<Output, String> {
        let options = ["-o", "AddressFamily=inet", "-o", "ControlPath=none"];
        self.run_with_options(&options, destination, script)
    }

    fn run_with_options(&self, options: &[&str], destination: &str, script: &str) -> Result<Output, String> {
        let mut command = self.ssh();
        // No test fails without BatchMode: the ssh of the tests skips it, as it does what comes before `--`.
        command
            .args(options)
            .args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=15", "-T", "--"])
            .arg(destination)
            .args(["sh", "-s"]);
        run_with(command, script, "ssh")
    }

    /// Runs `script` with this computer's sh, as [`Ssh::run`] does on a machine.
    pub fn run_here(&self, script: &str) -> Result<Output, String> {
        let mut command = command(&self.shell);
        command.arg("-s");
        run_with(command, script, "sh")
    }
}

fn run_with(mut command: Command, script: &str, name: &str) -> Result<Output, String> {
    let mut child: Child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{name} を起動できません: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        // One that exits before reading it all closes the pipe, and its exit says why.
        let _ = stdin.write_all(script.as_bytes());
    }
    child
        .wait_with_output()
        .map_err(|e| format!("{name} の終わりを読めません: {e}"))
}

/// The last line of `bytes` that says something.
pub fn last_line(bytes: &[u8]) -> Option<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::trim)
        .rev()
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}
