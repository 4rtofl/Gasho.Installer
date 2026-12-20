// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The work on a machine, as scripts for sh that ssh runs there: gasho-daemon (`/daemon/install.sh`), gasho-hub with
//! gasho-web (`/hub/install.sh`), the registration of a gasho-daemon with a code of `gasho-hub pair`, and Senju
//! (`/senju/install.sh`). An install.sh is fetched to a file before it runs: `curl … | sh` would run an empty script,
//! and succeed, when the fetch fails.
//!
//! [`run`] runs a [`Job`] of the flow; the program runs each on a thread of its own.

use std::process::Output;
use std::sync::Mutex;

use crate::flow::{Job, Target};
use crate::hosts::Destination;
use crate::release;
use crate::ssh::{self, Ssh};
use crate::system::{self, System};

/// Where Gasho's releases are.
pub const RELEASES: &str = "https://gasho.4rtofl.org";
/// What a script prints when the machine's services stop as its user logs out: Linux without
/// `loginctl enable-linger`, which only an administrator may turn on where polkit does not let the user.
pub const LINGER_OFF: &str = "gasho-installer: linger=no";
/// gasho-web's port: where a gasho-daemon and a Senju register, and a browser opens Gasho.
pub const WEB_PORT: u16 = 7740;
/// gasho-hub's port: what Gasho.GPUI talks to.
pub const HUB_PORT: u16 = 7742;

/// `http://host:port`, with an IPv6 address in brackets.
pub fn url(hostname: &str, port: u16) -> String {
    if hostname.contains(':') {
        format!("http://[{hostname}]:{port}")
    } else {
        format!("http://{hostname}:{port}")
    }
}

/// gasho-web on the machine gasho-hub is on.
pub fn web_url(hub: &Destination) -> String {
    url(&hub.hostname, WEB_PORT)
}

/// gasho-hub.
pub fn hub_url(hub: &Destination) -> String {
    url(&hub.hostname, HUB_PORT)
}

/// `value` in single quotes, for sh.
pub fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', r"'\''"))
}

/// Turns on lingering for the user where it may, and says so where it stays off.
const LINGER: &str = r#"if [ "$(uname -s)" = Linux ] && command -v loginctl >/dev/null 2>&1; then
  u=$(id -un)
  if [ "$(loginctl show-user "$u" -p Linger --value 2>/dev/null)" != yes ]; then
    loginctl enable-linger "$u" >/dev/null 2>&1
    [ "$(loginctl show-user "$u" -p Linger --value 2>/dev/null)" = yes ] || echo "gasho-installer: linger=no"
  fi
fi
"#;

/// A script that fetches the install.sh at `url` and runs it with `args` (for sh, quoted), then (with `services`) sees
/// to lingering. It is in braces so that sh reads it whole before it runs any of it, and what it runs reads no more of
/// it.
pub fn fetch_and_run(url: &str, args: &str, services: bool) -> String {
    format!(
        "{{\nf=$(mktemp) || exit 1\ntrap 'rm -f \"$f\"' EXIT\n\
         curl -fsSL {url} -o \"$f\" || {{ echo \"could not fetch {url}\" >&2; exit 1; }}\n\
         sh \"$f\" {args} </dev/null || exit $?\n{linger}}}\n",
        url = quote(url),
        linger = if services { LINGER } else { "" },
    )
}

/// A script that runs one of the user's commands in `~/.local/bin`, where Gasho's install.sh puts them, with `args`
/// (for sh, quoted).
fn command_script(program: &str, args: &str) -> String {
    format!("{{\n\"$HOME/.local/bin/{program}\" {args} </dev/null\n}}\n")
}

/// What a script's end says: the notes of a success, or why it failed.
pub fn outcome(output: &Output) -> Result<Vec<String>, String> {
    if !output.status.success() {
        let why = ssh::last_line(&output.stderr)
            .or_else(|| ssh::last_line(&output.stdout))
            .unwrap_or_else(|| match output.status.code() {
                Some(code) => format!("{code} で終わりました"),
                None => "途中で止まりました".to_owned(),
            });
        return Err(why);
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut notes = Vec::new();
    if stdout.lines().any(|line| line.trim() == LINGER_OFF) {
        notes.push(
            "ログアウトすると止まります。その機器で sudo loginctl enable-linger $(id -un) を流してください".to_owned(),
        );
    }
    Ok(notes)
}

/// gasho-daemon on `destination`. It is registered with gasho-hub after ([`register`]).
pub fn daemon(ssh: &Ssh, destination: &str) -> Result<Vec<String>, String> {
    let script = fetch_and_run(&format!("{RELEASES}/daemon/install.sh"), "", true);
    outcome(&ssh.run(destination, &script)?)
}

/// gasho-hub on `destination`, and gasho-web, which its install.sh puts in after it.
pub fn hub(ssh: &Ssh, destination: &str) -> Result<Vec<String>, String> {
    let script = fetch_and_run(&format!("{RELEASES}/hub/install.sh"), "", true);
    outcome(&ssh.run(destination, &script)?)
}

/// The code in what `gasho-hub pair` prints: `registration code: ABCD-EF23`.
pub fn parse_code(stdout: &str) -> Option<String> {
    stdout
        .lines()
        .find_map(|line| line.trim().strip_prefix("registration code:"))
        .map(|code| code.trim().to_owned())
        .filter(|code| !code.is_empty())
}

/// `gasho-hub pair` runs on gasho-hub's machine one at a time: each writes its code into the same database.
static PAIRING: Mutex<()> = Mutex::new(());

/// A registration code of gasho-hub on `hub`: good for one registration, for 10 minutes.
pub fn pair_code(ssh: &Ssh, hub: &str) -> Result<String, String> {
    let _one_at_a_time = PAIRING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let output = ssh.run(hub, &command_script("gasho-hub", "pair"))?;
    outcome(&output).map_err(|why| format!("gasho-hub pair: {why}"))?;
    parse_code(&String::from_utf8_lossy(&output.stdout))
        .ok_or_else(|| "gasho-hub pair が登録コードを出しませんでした".to_owned())
}

/// Registers the gasho-daemon on `destination` with gasho-hub on `hub`, through gasho-web at `server`.
pub fn register(ssh: &Ssh, destination: &str, hub: &str, server: &str) -> Result<Vec<String>, String> {
    let code = pair_code(ssh, hub)?;
    let args = format!("register --server {} --code {}", quote(server), quote(&code));
    let script = command_script("gasho-daemon", &args);
    outcome(&ssh.run(destination, &script)?)
}

/// Senju on `destination` (this computer when `None`, but for Windows: [`release::senju_windows`]), registered with
/// gasho-hub on `hub` through gasho-web at `server`.
pub fn senju(ssh: &Ssh, destination: Option<&str>, hub: &str, server: &str) -> Result<Vec<String>, String> {
    let code = pair_code(ssh, hub)?;
    let args = format!("--server {} --code {}", quote(server), quote(&code));
    let script = fetch_and_run(&format!("{RELEASES}/senju/install.sh"), &args, false);
    let output = match destination {
        Some(destination) => ssh.run(destination, &script)?,
        None => ssh::run_here(&script)?,
    };
    outcome(&output)
}

/// How a job ended, for [`crate::flow::Flow::probed`] or [`crate::flow::Flow::finished`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Probed(Result<System, String>),
    Finished(Result<Vec<String>, String>),
}

/// Runs `job`: it waits on ssh and the network, so not on the window's thread.
pub fn run(ssh: &Ssh, job: &Job) -> Ended {
    match job {
        Job::Probe { destination, .. } => Ended::Probed(system::probe(ssh, &destination.name)),
        Job::Daemon { destination, .. } => Ended::Finished(daemon(ssh, &destination.name)),
        Job::Hub { destination, .. } => Ended::Finished(hub(ssh, &destination.name)),
        Job::Register { destination, hub, .. } => {
            Ended::Finished(register(ssh, &destination.name, &hub.name, &web_url(hub)))
        }
        Job::Gpui { hub } => Ended::Finished(release::gpui(ssh, hub)),
        Job::Senju { target, hub, .. } => Ended::Finished(match target {
            Target::Remote(destination) => senju(ssh, Some(&destination.name), &hub.name, &web_url(hub)),
            Target::Here if cfg!(windows) => release::senju_windows(ssh, hub),
            Target::Here => senju(ssh, None, &hub.name, &web_url(hub)),
        }),
    }
}
