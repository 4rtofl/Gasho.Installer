// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! What a machine is: its OS, its CPU and whether it has a desktop, as 「接続する」 reads it over ssh ([`PROBE`]), or
//! as this computer knows it of itself.

use crate::ssh::{self, Ssh};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Os {
    Mac,
    Linux,
    Windows,
    /// The kernel `uname -s` names.
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct System {
    pub os: Os,
    /// `uname -m`'s word: `arm64` (a Mac), `x86_64`.
    pub arch: String,
    /// The OS and its version: `macOS 15.5`, `Ubuntu 24.04`.
    pub name: String,
    /// A desktop to draw on: every Mac, and a Linux with a session of X11 or Wayland to log in to.
    pub desktop: bool,
}

impl System {
    /// The machine's name in the archives of Gasho's releases, for the machines they are built for.
    pub fn platform(&self) -> Option<&'static str> {
        match (&self.os, self.arch.as_str()) {
            (Os::Mac, "arm64" | "aarch64") => Some("darwin-arm64"),
            (Os::Linux, "x86_64" | "amd64") => Some("linux-x64"),
            (Os::Windows, "x86_64" | "amd64" | "AMD64") => Some("windows-x64"),
            _ => None,
        }
    }

    /// What a row shows of it: `Ubuntu 24.04 · x86_64`.
    pub fn label(&self) -> String {
        format!("{} · {}", self.name, self.arch)
    }

    /// This computer.
    pub fn here() -> System {
        let os = match std::env::consts::OS {
            "macos" => Os::Mac,
            "linux" => Os::Linux,
            "windows" => Os::Windows,
            other => Os::Other(other.to_owned()),
        };
        let arch = match (std::env::consts::OS, std::env::consts::ARCH) {
            ("macos", "aarch64") => "arm64".to_owned(),
            (_, arch) => arch.to_owned(),
        };
        let name = match os {
            Os::Mac => match ssh::command("sw_vers").arg("-productVersion").output() {
                Ok(out) if out.status.success() => {
                    format!("macOS {}", String::from_utf8_lossy(&out.stdout).trim())
                }
                _ => "macOS".to_owned(),
            },
            Os::Linux => std::fs::read_to_string("/etc/os-release")
                .ok()
                .and_then(|text| os_release_name(&text))
                .unwrap_or_else(|| "Linux".to_owned()),
            Os::Windows => "Windows".to_owned(),
            Os::Other(ref kernel) => kernel.clone(),
        };
        // The installer is drawing a window on it.
        System {
            os,
            arch,
            name,
            desktop: true,
        }
    }
}

/// `NAME` and `VERSION_ID` of /etc/os-release: `Ubuntu 24.04`, `Debian 12` (without its " GNU/Linux").
fn os_release_name(text: &str) -> Option<String> {
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .map(|value| value.trim().trim_matches(['"', '\'']).to_owned())
    };
    let name = value("NAME")?.replace(" GNU/Linux", "");
    Some(match value("VERSION_ID") {
        Some(version) if !version.is_empty() => format!("{name} {version}"),
        _ => name,
    })
}

/// The lines of sh that print `key=value` lines of what a machine is: [`PROBE`] and [`crate::status::SCRIPT`] run
/// them.
macro_rules! probe_lines {
    () => {
        r#"kernel=$(uname -s 2>/dev/null)
echo "kernel=$kernel"
echo "arch=$(uname -m 2>/dev/null)"
case "$kernel" in
  Darwin)
    echo "name=macOS $(sw_vers -productVersion 2>/dev/null)"
    echo "desktop=yes" ;;
  Linux)
    if [ -r /etc/os-release ]; then
      name=$(. /etc/os-release 2>/dev/null; printf '%s %s' "${NAME:-Linux}" "${VERSION_ID:-}")
    fi
    echo "name=${name:-Linux}"
    desktop=no
    for f in /usr/share/xsessions/*.desktop /usr/share/wayland-sessions/*.desktop; do
      [ -e "$f" ] && desktop=yes
    done
    echo "desktop=$desktop" ;;
esac
"#
    };
}
pub(crate) use probe_lines;

/// What 「接続する」 runs with sh on a machine: `key=value` lines of what it is. It is in braces so that sh reads it
/// whole before running it.
pub const PROBE: &str = concat!("{\n", probe_lines!(), "}\n");

/// The machine [`PROBE`]'s answer says. Windows has no sh: its OpenSSH server runs the command with cmd.exe or
/// PowerShell, which say they do not know `'sh'`, in quotes whatever their language and code page (the rest of a
/// Japanese one reads as replacement characters); Git for Windows's sh, if it is there, says its kernel is MINGW, MSYS
/// or CYGWIN.
pub fn parse_probe(succeeded: bool, stdout: &str, stderr: &str) -> Result<System, String> {
    let windows = || System {
        os: Os::Windows,
        arch: "x86_64".to_owned(),
        name: "Windows".to_owned(),
        desktop: true,
    };
    if !succeeded && stderr.contains("'sh'") {
        return Ok(windows());
    }
    let value = |key: &str| {
        stdout
            .lines()
            .find_map(|line| line.trim().strip_prefix(key)?.strip_prefix('='))
            .map(str::trim)
    };
    let kernel = value("kernel").unwrap_or_default();
    if ["MINGW", "MSYS", "CYGWIN"]
        .iter()
        .any(|prefix| kernel.starts_with(prefix))
    {
        return Ok(windows());
    }
    if !succeeded || kernel.is_empty() {
        return Err(ssh::last_line(stderr.as_bytes()).unwrap_or_else(|| "機器が答えませんでした".to_owned()));
    }
    let os = match kernel {
        "Darwin" => Os::Mac,
        "Linux" => Os::Linux,
        other => Os::Other(other.to_owned()),
    };
    let name = match value("name").map(|name| name.replace(" GNU/Linux", "")) {
        Some(name) if !name.trim().is_empty() => name.trim().to_owned(),
        _ => kernel.to_owned(),
    };
    Ok(System {
        os,
        arch: value("arch").unwrap_or_default().to_owned(),
        name,
        desktop: value("desktop") == Some("yes"),
    })
}

/// Connects to `destination` and reads what it is.
pub fn probe(ssh: &Ssh, destination: &str) -> Result<System, String> {
    let output = ssh.run(destination, PROBE)?;
    parse_probe(
        output.status.success(),
        &String::from_utf8_lossy(&output.stdout),
        &String::from_utf8_lossy(&output.stderr),
    )
}
