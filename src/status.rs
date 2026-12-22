// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! What is on a machine, read without changing it: what the machine is ([`crate::system`]), the versions of
//! gasho-hub, gasho-web, gasho-daemon and gasho-senju where their install.sh puts them, and Claude Code, with whether
//! someone is logged in to it. One ssh connection reads it all ([`SCRIPT`]); this computer runs the same script with
//! its own sh, but for Windows, which has none, and Gasho.GPUI, whose program says no version.

use crate::release;
use crate::ssh::{self, Ssh};
use crate::system::{self, System, probe_lines};

/// Claude Code on a machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claude {
    /// The first word of `claude --version`: `2.1.11`.
    pub version: String,
    /// Where it is on the machine, an absolute path: what 「ログインする」 runs.
    pub path: String,
    pub logged_in: bool,
}

/// What is on a machine. A program that is not there is `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub system: System,
    pub hub: Option<String>,
    /// gasho-web, which gasho-hub's install.sh puts in after it: the dashboard shows it in gasho-hub's cell.
    pub web: Option<String>,
    pub daemon: Option<String>,
    /// Gasho.GPUI, read on this computer alone: `Some("")` when it is in and its version is not known (an installer
    /// before the dashboard put it in without one).
    pub gpui: Option<String>,
    pub senju: Option<String>,
    pub claude: Option<Claude>,
}

/// What reads a machine, with sh: [`crate::system::PROBE`]'s lines, then `key=value` lines of what is on it. gasho-hub,
/// gasho-web and gasho-daemon are in `~/.local/bin`; gasho-senju too on Linux, and in its app in `/Applications` on
/// macOS (`GASHO_SENJU_APPLICATIONS`, as Senju's install.sh reads it). Claude Code's install.sh puts it in
/// `~/.local/bin`, and one put in otherwise is looked for on the PATH. Someone is logged in to it when `~/.claude.json`
/// has their account (`oauthAccount`): macOS keeps the credentials in the Keychain, and Linux also in
/// `~/.claude/.credentials.json`.
pub const SCRIPT: &str = concat!(
    "{\n",
    probe_lines!(),
    r#"version() {
  [ -x "$1" ] && "$1" version </dev/null 2>/dev/null | head -n 1
}
echo "hub=$(version "$HOME/.local/bin/gasho-hub")"
echo "web=$(version "$HOME/.local/bin/gasho-web")"
echo "daemon=$(version "$HOME/.local/bin/gasho-daemon")"
case "$kernel" in
  Darwin) senju="${GASHO_SENJU_APPLICATIONS:-/Applications}/Gasho Senju.app/Contents/MacOS/gasho-senju" ;;
  *) senju="$HOME/.local/bin/gasho-senju" ;;
esac
echo "senju=$(version "$senju")"
claude="$HOME/.local/bin/claude"
[ -x "$claude" ] || claude=$(command -v claude 2>/dev/null) || claude=
if [ -n "$claude" ] && [ -x "$claude" ]; then
  echo "claude=$("$claude" --version </dev/null 2>/dev/null | head -n 1)"
  echo "claude_path=$claude"
  if grep -q '"oauthAccount"' "$HOME/.claude.json" 2>/dev/null || [ -s "$HOME/.claude/.credentials.json" ]; then
    echo "claude_login=yes"
  else
    echo "claude_login=no"
  fi
fi
"#,
    "}\n"
);

/// The machine [`SCRIPT`]'s answer says.
pub fn parse(succeeded: bool, stdout: &str, stderr: &str) -> Result<Status, String> {
    let system = system::parse_probe(succeeded, stdout, stderr)?;
    let value = |key: &str| {
        stdout
            .lines()
            .find_map(|line| line.trim().strip_prefix(key)?.strip_prefix('='))
            .map(str::trim)
            .filter(|value| !value.is_empty())
    };
    // gasho-senju says `gasho-senju 1.2.0`; gasho-hub, gasho-web and gasho-daemon say their version alone.
    let version = |key: &str| {
        value(key)
            .and_then(|said| said.split_whitespace().last())
            .map(str::to_owned)
    };
    // Claude Code is used at an absolute path without control characters, and is not there otherwise.
    let claude = value("claude_path")
        .filter(|path| path.starts_with('/') && !path.contains(char::is_control))
        .map(|path| Claude {
            version: value("claude")
                .and_then(|said| said.split_whitespace().next())
                .unwrap_or_default()
                .to_owned(),
            path: path.to_owned(),
            logged_in: value("claude_login") == Some("yes"),
        });
    Ok(Status {
        system,
        hub: version("hub"),
        web: version("web"),
        daemon: version("daemon"),
        gpui: None,
        senju: version("senju"),
        claude,
    })
}

/// Connects to `destination` and reads what is on it.
pub fn read(ssh: &Ssh, destination: &str) -> Result<Status, String> {
    let output = ssh.run(destination, SCRIPT)?;
    parse(
        output.status.success(),
        &String::from_utf8_lossy(&output.stdout),
        &String::from_utf8_lossy(&output.stderr),
    )
}

/// What is on this computer.
pub fn read_here() -> Result<Status, String> {
    let here = System::here();
    let mut status = if cfg!(windows) {
        Status {
            system: here,
            hub: None,
            web: None,
            daemon: None,
            gpui: None,
            senju: release::senju_windows_version(),
            claude: None,
        }
    } else {
        let output = ssh::run_here(SCRIPT)?;
        let status = parse(
            output.status.success(),
            &String::from_utf8_lossy(&output.stdout),
            &String::from_utf8_lossy(&output.stderr),
        )?;
        // The installer draws its window on it: it has a desktop, whatever its sessions say.
        Status { system: here, ..status }
    };
    status.gpui = release::gpui_version();
    Ok(status)
}
