// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The new versions of Gasho's programs, and their updates from the dashboard (4rtofl/Gasho.Epic#1120). 「更新を調べる」
//! reads the version of each program's latest Beta release (`<releases>/<program>/latest.json`) and the installer's
//! newest release on GitHub (`installer-v<version>`). A program older than its latest release is updated on its machine
//! as Gasho's screen updates it:
//!
//! - gasho-daemon: `gasho-daemon update <version>`, which has the gasho-daemon running as the service update itself
//!   (daemon.update) and waits for the new version's trial
//! - gasho-hub and gasho-web: `service use <version>`, which fetches the version and switches to it on trial, as an
//!   update does; gasho-hub first, as a new gasho-web may need a new gasho-hub
//! - Senju: its install.sh without a code, which updates the gasho-senju registered before and keeps its registration
//!   (a Windows one on this computer: [`release::update_senju_windows`])
//! - Gasho.GPUI, on this computer: [`release::update_gpui`]
//!
//! The installer replaces itself ([`crate::self_update`]), or opens its release's page where it cannot ([`Way`]).

use std::fmt::Write as _;

use serde::Deserialize;

use crate::dashboard::Column;
use crate::install::{self, quote};
use crate::ssh::Ssh;
use crate::{release, self_update};

/// The installer's releases on GitHub, newest first. A pre-release is one of Beta's: the installer is on Beta alone.
pub const INSTALLER_RELEASES: &str = "https://api.github.com/repos/4rtofl/Gasho.Installer/releases?per_page=100";
/// The page of the installer's release of a version, after this.
pub const INSTALLER_RELEASE_PAGE: &str = "https://github.com/4rtofl/Gasho.Installer/releases/tag/installer-v";

/// A program whose latest release is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Program {
    Hub,
    Daemon,
    Web,
    Gpui,
    Senju,
}

impl Program {
    pub const ALL: [Program; 5] = [
        Program::Hub,
        Program::Daemon,
        Program::Web,
        Program::Gpui,
        Program::Senju,
    ];

    /// Its folder at gasho.4rtofl.org.
    pub fn path(self) -> &'static str {
        match self {
            Program::Hub => "hub",
            Program::Daemon => "daemon",
            Program::Web => "web",
            Program::Gpui => "gpui",
            Program::Senju => "senju",
        }
    }

    /// Its command, in `~/.local/bin` where its install.sh puts it.
    pub fn command(self) -> &'static str {
        match self {
            Program::Hub => "gasho-hub",
            Program::Daemon => "gasho-daemon",
            Program::Web => "gasho-web",
            Program::Gpui => "gasho-gpui",
            Program::Senju => "gasho-senju",
        }
    }
}

/// How the installer's new release goes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// 「更新する」: the installer replaces itself.
    Replace,
    /// 「開く」, the release's page, until the app is moved: macOS runs an app opened where it was downloaded from a
    /// place that cannot be written.
    Move,
    /// 「開く」, the release's page.
    Page,
}

/// A release of the installer newer than this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewInstaller {
    pub version: String,
    pub way: Way,
}

/// What 「更新を調べる」 read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Latest {
    /// The version of each program's latest release, in the order of [`Program::ALL`], or why it could not be read.
    pub programs: [Result<String, String>; 5],
    /// The installer's release newer than this one, if any, or why its releases could not be read.
    pub installer: Result<Option<NewInstaller>, String>,
}

impl Latest {
    pub fn of(&self, program: Program) -> &Result<String, String> {
        &self.programs[program as usize]
    }
}

/// `x.y.z` as numbers; `None` for anything else: a version is data from elsewhere.
pub fn version_key(version: &str) -> Option<(u64, u64, u64)> {
    let parts = version
        .split('.')
        .map(|part| {
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            part.parse().ok()
        })
        .collect::<Option<Vec<u64>>>()?;
    match parts[..] {
        [x, y, z] => Some((x, y, z)),
        _ => None,
    }
}

/// Whether `latest` is newer than the version `installed`. One whose version is not known (an installer before the
/// dashboard put Gasho.GPUI in without one) is older.
pub fn newer(latest: &str, installed: &str) -> bool {
    match (version_key(latest), version_key(installed)) {
        (Some(latest), Some(installed)) => latest > installed,
        (Some(_), None) => true,
        (None, _) => false,
    }
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
}

/// The version of the latest release of `program` at `releases`.
fn latest_version(agent: &ureq::Agent, releases: &str, program: Program) -> Result<String, String> {
    let url = format!("{releases}/{}/latest.json", program.path());
    let bytes = release::get(agent, &url, 1 << 20)?;
    let manifest: Manifest = serde_json::from_slice(&bytes).map_err(|e| format!("{url} が読めません: {e}"))?;
    match version_key(&manifest.version) {
        Some(_) => Ok(manifest.version),
        None => Err(format!("{url} の版 {} は x.y.z の形ではありません", manifest.version)),
    }
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
}

/// The installer's newest release in the list at `url` (GitHub's), when it is newer than `current`. A draft is not out.
fn installer_latest(agent: &ureq::Agent, url: &str, current: &str) -> Result<Option<String>, String> {
    let bytes = release::get(agent, url, 4 << 20)?;
    let releases: Vec<GithubRelease> =
        serde_json::from_slice(&bytes).map_err(|e| format!("インストーラーのリリースの一覧が読めません: {e}"))?;
    let newest = releases
        .iter()
        .filter(|r| !r.draft)
        .filter_map(|r| r.tag_name.strip_prefix("installer-v"))
        .filter_map(|version| Some((version_key(version)?, version)))
        .max_by_key(|(key, _)| *key)
        .map(|(_, version)| version);
    Ok(newest.filter(|version| newer(version, current)).map(str::to_owned))
}

/// Reads the latest releases of Gasho's programs at `releases`, each on a thread of its own, and the installer's at
/// `installer`, for an installer of version `current`. One that cannot be read says why, and the others are read.
pub fn check(releases: &str, installer: &str, current: &str) -> Latest {
    let agent = release::agent();
    std::thread::scope(|s| {
        let programs = Program::ALL.map(|program| {
            let agent = agent.clone();
            s.spawn(move || latest_version(&agent, releases, program))
        });
        let installer = installer_latest(&agent, installer, current).map(|newer| {
            newer.map(|version| NewInstaller {
                version,
                way: std::env::current_exe().map_or(Way::Page, |program| self_update::way(&program)),
            })
        });
        Latest {
            programs: programs.map(|read| read.join().unwrap_or_else(|_| Err("読む途中で止まりました".to_owned()))),
            installer,
        }
    })
}

/// A script that updates each program of `to` on its machine, in order: it stops at the first that fails.
fn script(to: &[(Program, String)]) -> String {
    let mut script = String::from("{\n");
    for (program, version) in to {
        let args = match program {
            Program::Daemon => format!("update {}", quote(version)),
            _ => format!("service use {}", quote(version)),
        };
        let _ = writeln!(
            script,
            "\"$HOME/.local/bin/{}\" {args} </dev/null || exit $?",
            program.command()
        );
    }
    script.push_str("}\n");
    script
}

/// Updates the programs of `column` on `destination` (this computer when `None`) to the versions `to`, from the
/// releases at `releases`.
pub fn run(
    ssh: &Ssh,
    releases: &str,
    column: Column,
    destination: Option<&str>,
    to: &[(Program, String)],
) -> Result<Vec<String>, String> {
    match column {
        Column::Hub | Column::Daemon => install::outcome(&install::run_on(ssh, destination, &script(to))?),
        Column::Senju if destination.is_none() && cfg!(windows) => {
            release::update_senju_windows(&format!("{releases}/{}", Program::Senju.path()))
        }
        Column::Senju => {
            let script = install::fetch_and_run(&format!("{releases}/{}/install.sh", Program::Senju.path()), "", false);
            install::outcome(&install::run_on(ssh, destination, &script)?)
        }
        Column::Desktop => release::update_gpui(
            &format!("{releases}/{}", Program::Gpui.path()),
            &release::gpui_dir()?,
            true,
        ),
        Column::Claude => Err("Claude Code はインストーラーからは更新しません".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_x_y_z_and_compares_as_numbers() {
        assert_eq!(version_key("1.110.2"), Some((1, 110, 2)));
        for bad in ["", "1.110", "1.110.2.1", "1.110.x", "v1.110.2", "1..2", "1.110.-2"] {
            assert_eq!(version_key(bad), None, "{bad}");
        }
        assert!(newer("1.110.10", "1.110.9"));
        assert!(!newer("1.110.2", "1.110.2"));
        assert!(!newer("1.109.9", "1.110.0"));
        assert!(newer("1.110.0", ""));
        assert!(!newer("next", "1.110.0"));
    }
}
