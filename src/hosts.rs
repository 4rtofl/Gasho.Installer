// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The SSH destinations step 1 lists, and the ones 「＋」 adds: only those ssh has connected to before, whose host key
//! is in a known_hosts, since the installer cannot ask whether to trust a new one. The Hosts of `~/.ssh/config` (and
//! of the files it includes) come first, then the names in the user's known_hosts that no Host already stands for.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::ssh::{Resolved, Ssh};

/// Git's services, which are in many a known_hosts and run nothing of Gasho.
pub const GIT_HOSTS: &[&str] = &[
    "github.com",
    "ssh.github.com",
    "gitlab.com",
    "bitbucket.org",
    "altssh.bitbucket.org",
    "codeberg.org",
    "ssh.dev.azure.com",
    "vs-ssh.visualstudio.com",
];

/// A name no Host is likely to match, to read what `Host *` gives every destination (the user's known_hosts).
const ANY_HOST: &str = "gasho-installer-any-host";

/// How deep `Include`s are followed: ssh itself stops at 16.
const INCLUDE_DEPTH: usize = 8;

/// An SSH destination: what ssh is given, and where that connects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    /// What ssh is given: a Host of the config, `user@host` or `ssh://host:port`.
    pub name: String,
    pub user: String,
    pub hostname: String,
    pub port: u16,
}

impl Destination {
    pub fn new(name: &str, resolved: &Resolved) -> Destination {
        Destination {
            name: name.to_owned(),
            user: resolved.user.clone(),
            hostname: resolved.hostname.clone(),
            port: resolved.port,
        }
    }

    /// `user@hostname`, with the port when it is not 22: what a row shows beside the name.
    pub fn address(&self) -> String {
        let user = if self.user.is_empty() {
            String::new()
        } else {
            format!("{}@", self.user)
        };
        match (self.port, self.hostname.contains(':')) {
            (22, _) => format!("{user}{}", self.hostname),
            (port, true) => format!("{user}[{}]:{port}", self.hostname),
            (port, false) => format!("{user}{}:{port}", self.hostname),
        }
    }
}

/// The keyword (in lower case) and the arguments of a line of ssh's config: `Key value` or `Key=value`.
fn config_line(line: &str) -> Option<(String, &str)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let end = line.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(line.len());
    let (key, rest) = line.split_at(end);
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('=').unwrap_or(rest).trim();
    Some((key.to_ascii_lowercase(), rest))
}

fn arguments(rest: &str) -> impl Iterator<Item = &str> {
    rest.split_whitespace()
        .map(|word| word.trim_matches('"'))
        .filter(|word| !word.is_empty())
}

/// The Hosts of a config's text that each name one machine: patterns (`*`, `?`) and negations (`!`) are left out.
pub fn config_hosts(text: &str) -> Vec<String> {
    let mut hosts: Vec<String> = Vec::new();
    for (key, rest) in text.lines().filter_map(config_line) {
        if key != "host" {
            continue;
        }
        for name in arguments(rest) {
            if !name.contains(['*', '?', '!']) && !hosts.iter().any(|host| host == name) {
                hosts.push(name.to_owned());
            }
        }
    }
    hosts
}

/// The paths of a config's `Include` lines, as written.
pub fn config_includes(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(config_line)
        .filter(|(key, _)| key == "include")
        .flat_map(|(_, rest)| arguments(rest).map(str::to_owned).collect::<Vec<_>>())
        .collect()
}

/// The names of a known_hosts' text, each as a destination for ssh: the first name of each line (ssh writes a host's
/// name before its address), `[host]:port` as `ssh://host:port`. Hashed names, patterns, negations, and the lines of
/// `@cert-authority` and `@revoked` are left out.
pub fn known_hosts_names(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with(['#', '@', '|']) {
            continue;
        }
        let Some(first) = line.split_whitespace().next().and_then(|hosts| hosts.split(',').next()) else {
            continue;
        };
        if first.is_empty() || first.contains(['*', '?', '!']) {
            continue;
        }
        let name = match first.strip_prefix('[').and_then(|rest| rest.split_once("]:")) {
            Some((host, port)) if host.contains(':') => format!("ssh://[{host}]:{port}"),
            Some((host, port)) => format!("ssh://{host}:{port}"),
            None => first.to_owned(),
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// Whether `name` matches `pattern`, with `*` and `?` as ssh's `Include` takes them.
fn matches(pattern: &[char], name: &[char]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some((&'*', rest)) => (0..=name.len()).any(|at| matches(rest, &name[at..])),
        Some((&'?', rest)) => !name.is_empty() && matches(rest, &name[1..]),
        Some((c, rest)) => name.first() == Some(c) && matches(rest, &name[1..]),
    }
}

/// The files an `Include` of the user's config names: a relative path is in `~/.ssh`, and `*` and `?` in the last part
/// of the path match the files of its folder.
fn include_files(pattern: &str, home: &Path) -> Vec<PathBuf> {
    let path = if let Some(rest) = pattern.strip_prefix("~/") {
        home.join(rest)
    } else if Path::new(pattern).is_absolute() {
        PathBuf::from(pattern)
    } else {
        home.join(".ssh").join(pattern)
    };
    let Some(last) = path.file_name().and_then(|name| name.to_str()) else {
        return vec![path];
    };
    if !last.contains(['*', '?']) {
        return vec![path];
    }
    let last: Vec<char> = last.chars().collect();
    let Some(dir) = path.parent() else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name: Vec<char> = entry.file_name().to_string_lossy().chars().collect();
            matches(&last, &name)
        })
        .map(|entry| entry.path())
        .collect();
    files.sort();
    files
}

fn read_config_hosts(config: &Path, home: &Path, depth: usize, hosts: &mut Vec<String>) {
    if depth > INCLUDE_DEPTH {
        return;
    }
    let Ok(text) = fs::read_to_string(config) else {
        return;
    };
    for name in config_hosts(&text) {
        if !hosts.contains(&name) {
            hosts.push(name);
        }
    }
    for pattern in config_includes(&text) {
        for file in include_files(&pattern, home) {
            read_config_hosts(&file, home, depth + 1, hosts);
        }
    }
}

fn is_git_host(hostname: &str) -> bool {
    GIT_HOSTS.iter().any(|host| host.eq_ignore_ascii_case(hostname))
}

/// Adds `destination` unless one listed has its name, or connects to the same host and port.
fn push_new(found: &mut Vec<Destination>, destination: Destination) {
    let listed = found.iter().any(|d| {
        d.name == destination.name
            || (d.hostname.eq_ignore_ascii_case(&destination.hostname) && d.port == destination.port)
    });
    if !listed {
        found.push(destination);
    }
}

/// The user's home folder.
pub fn home() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    var("HOME").or_else(|| var("USERPROFILE")).map(PathBuf::from)
}

/// The destinations step 1 lists, with `home` the user's home folder: the Hosts of the config (`ssh.config`, else
/// `~/.ssh/config`) ssh has connected to, then the other names of the user's known_hosts. Git's services are left
/// out. It runs `ssh -G` (which connects to nothing) once for each.
pub fn list(ssh: &Ssh, home: &Path) -> Vec<Destination> {
    let config = ssh.config.clone().unwrap_or_else(|| home.join(".ssh").join("config"));
    let mut names = Vec::new();
    read_config_hosts(&config, home, 0, &mut names);

    let mut found = Vec::new();
    for name in &names {
        let Ok(resolved) = ssh.resolve(name) else {
            continue;
        };
        if is_git_host(name) || is_git_host(&resolved.hostname) || !ssh.is_known(&resolved) {
            continue;
        }
        push_new(&mut found, Destination::new(name, &resolved));
    }

    let Ok(any) = ssh.resolve(ANY_HOST) else {
        return found;
    };
    for file in &any.user_known_hosts {
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        for name in known_hosts_names(&text) {
            let Ok(resolved) = ssh.resolve(&name) else {
                continue;
            };
            if !is_git_host(&resolved.hostname) {
                push_new(&mut found, Destination::new(&name, &resolved));
            }
        }
    }
    found
}

/// A destination kept by its name ([`crate::state::Saved::machines`]), as ssh says it connects now: its config may
/// have changed since. A name ssh cannot read its config for is left as it is, for ssh to say why when it connects.
pub fn destination(ssh: &Ssh, name: &str) -> Destination {
    match ssh.resolve(name) {
        Ok(resolved) => Destination::new(name, &resolved),
        Err(_) => Destination {
            name: name.to_owned(),
            user: String::new(),
            hostname: name.to_owned(),
            port: 22,
        },
    }
}

/// Why 「＋」 does not add a destination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddError {
    /// Nothing was written.
    Empty,
    /// What ssh would take as an option, or more than one word.
    Invalid(String),
    /// ssh could not read its config for it.
    Unresolved(String),
    /// ssh has not connected to it: its host key is in no known_hosts.
    Unknown(String),
}

impl fmt::Display for AddError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AddError::Empty => write!(f, "SSH の行き先を書いてください。"),
            AddError::Invalid(destination) => write!(f, "{destination} は SSH の行き先として使えません。"),
            AddError::Unresolved(why) => write!(f, "ssh が行き先を読めません: {why}"),
            AddError::Unknown(destination) => write!(
                f,
                "{destination} は初めて接続するサーバーなので、足せません。先に端末で ssh {destination} を流して、\
                 一度接続してから足してください。"
            ),
        }
    }
}

impl std::error::Error for AddError {}

/// The destination `typed` in 「＋」, once ssh is found to have connected to it before.
pub fn check_destination(ssh: &Ssh, typed: &str) -> Result<Destination, AddError> {
    let destination = typed.trim();
    if destination.is_empty() {
        return Err(AddError::Empty);
    }
    if destination.starts_with('-') || destination.contains(char::is_whitespace) {
        return Err(AddError::Invalid(destination.to_owned()));
    }
    let resolved = ssh.resolve(destination).map_err(AddError::Unresolved)?;
    if !ssh.is_known(&resolved) {
        return Err(AddError::Unknown(destination.to_owned()));
    }
    Ok(Destination::new(destination, &resolved))
}
