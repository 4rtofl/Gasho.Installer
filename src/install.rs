// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The work on a machine, as scripts for sh that ssh runs there (or this computer's sh, for this computer):
//! gasho-daemon (`/daemon/install.sh`), gasho-hub (`/hub/install.sh`), the registration of a
//! gasho-daemon with a code of `gasho-hub pair`, Senju (`/senju/install.sh`), and Claude Code (its install.sh, run with
//! bash as its page says). An install.sh is fetched to a file before it runs: `curl … | sh` would run an empty script,
//! and succeed, when the fetch fails.
//!
//! [`run`] runs a [`Job`] of the flow, and [`run_dashboard`] one of the dashboard; the program runs each on a thread of
//! its own.
//!
//! gasho-hub on this computer gives its codes from this computer's sh. This computer reaches it at 127.0.0.1, and a
//! machine at the address its ssh connection from this computer comes from ([`server`]). Where the machine cannot
//! register at that address, no code is made ([`seen_from`]).

use std::net::IpAddr;
use std::process::Output;
use std::sync::Mutex;

use crate::dashboard::{self, Column};
use crate::flow::{Job, Target};
use crate::hosts::Destination;
use crate::ssh::{self, Ssh};
use crate::system::{self, System};
use crate::{release, self_update, status, update};

/// Where Gasho's releases are.
pub const RELEASES: &str = "https://gasho.4rtofl.org";
/// Claude Code's install.sh, which puts it in `~/.local/bin/claude`.
pub const CLAUDE: &str = "https://claude.ai/install.sh";
/// What a script prints when the machine's services stop as its user logs out: Linux without
/// `loginctl enable-linger`, which only an administrator may turn on where polkit does not let the user.
pub const LINGER_OFF: &str = "gasho-installer: linger=no";
/// gasho-hub's port: where a gasho-daemon, a Senju and Gasho.GPUI register. gasho-web's, 7740, takes no registration.
pub const HUB_PORT: u16 = 7742;

/// `http://host:port`, with an IPv6 address in brackets.
pub fn url(hostname: &str, port: u16) -> String {
    if hostname.contains(':') {
        format!("http://[{hostname}]:{port}")
    } else {
        format!("http://{hostname}:{port}")
    }
}

/// Where this computer reaches gasho-hub on it: it listens on every IPv4 address.
const LOOPBACK: &str = "127.0.0.1";

/// What prints the address a machine's ssh connection comes from: `SSH_CONNECTION` is that address and port, then the
/// machine's own.
const CONNECTION: &str = "{\necho \"connection=$SSH_CONNECTION\"\n}\n";

/// The address in what [`CONNECTION`] printed.
pub fn parse_connection(stdout: &str) -> Option<String> {
    stdout
        .lines()
        .find_map(|line| line.trim().strip_prefix("connection="))?
        .split_whitespace()
        .next()
        .map(str::to_owned)
}

/// This computer's address as `destination` sees it, where it registers with gasho-hub: where the installer's ssh
/// connection to it comes from. When that is an IPv6 address it cannot register at, the one it sees over IPv4: a name
/// of the LAN's (`studio.local`) may lead to a link-local address first. ssh knows the machine's host key there too.
pub fn seen_from(ssh: &Ssh, destination: &str) -> Result<String, String> {
    let address = connection_from(destination, &ssh.run(destination, CONNECTION)?)?;
    registers_at(destination, &address).or_else(|why| {
        if !address.contains(':') {
            return Err(why);
        }
        let over_ipv4 = ssh.run_over_ipv4(destination, CONNECTION);
        match over_ipv4.and_then(|output| connection_from(destination, &output)) {
            Ok(address) => registers_at(destination, &address),
            Err(_) => Err(why),
        }
    })
}

fn connection_from(destination: &str, output: &Output) -> Result<String, String> {
    outcome(output)?;
    parse_connection(&String::from_utf8_lossy(&output.stdout)).ok_or_else(|| no_address(destination))
}

fn no_address(destination: &str) -> String {
    format!("{destination} から見たこのコンピューターの住所が分かりません")
}

/// `address`, where `destination` sees this computer, for the URL it registers at, or why it cannot register there.
fn registers_at(destination: &str, address: &str) -> Result<String, String> {
    // sshd names the interface of a link-local address (`fe80::1%eth0`).
    let ip = address.split('%').next().unwrap_or(address);
    let ip = ip
        .parse::<IpAddr>()
        .map_err(|_| no_address(destination))?
        .to_canonical();
    if ip.is_loopback() {
        // A forwarded port: at that address, the machine reaches itself, and whatever listens there gets the code.
        return Err(format!(
            "{destination} からは、このコンピューターが {destination} 自身の住所（{ip}）に見えます。~/.ssh/config の HostName を、ポート転送を通らずにつながる {destination} の住所に変えてください"
        ));
    }
    if matches!(ip, IpAddr::V6(ip) if ip.is_unicast_link_local()) {
        // It needs the interface's name, which a URL cannot have.
        return Err(format!(
            "{destination} とは IPv6 のリンクローカルの住所（{address}）でつながっていて、この住所には登録できません。~/.ssh/config の HostName を、{destination} の IPv4 の住所に変えてください"
        ));
    }
    if is_public(ip) {
        return Err(format!(
            "{destination} からは、このコンピューターが公の IP アドレス（{ip}）に見えます。通信が暗号化されないので、登録できません。~/.ssh/config の HostName を、{destination} の LAN か Tailscale の住所に変えてください（Tailscale なら、このコンピューターの ~/.config/gasho/hub.env に GASHO_ALLOW_NETS=lan,tailscale も要ります）"
        ));
    }
    Ok(ip.to_string())
}

/// Whether gasho-daemon takes `ip` for a public address, which it does not register with over http (`http_to` in its
/// config.rs). gasho-hub answers none of these either, unless its GASHO_ALLOW_NETS says so.
fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let tailscale = ip.octets()[0] == 100 && ip.octets()[1] & 0xc0 == 64;
            !(tailscale || ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified())
        }
        // Tailscale's are unique local ones.
        IpAddr::V6(ip) => {
            !(ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local() || ip.is_unspecified())
        }
    }
}

/// gasho-hub on `hub`, as `from` (this computer when `None`) reaches it.
pub fn server(ssh: &Ssh, hub: &Target, from: Option<&str>) -> Result<String, String> {
    let host = match (hub, from) {
        (Target::Remote(hub), _) => hub.hostname.clone(),
        (Target::Here, None) => LOOPBACK.to_owned(),
        (Target::Here, Some(from)) => seen_from(ssh, from)?,
    };
    Ok(url(&host, HUB_PORT))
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
    fetch_and_run_with("sh", url, args, services)
}

/// [`fetch_and_run`], with `shell` running the install.sh.
fn fetch_and_run_with(shell: &str, url: &str, args: &str, services: bool) -> String {
    format!(
        "{{\nf=$(mktemp) || exit 1\ntrap 'rm -f \"$f\"' EXIT\n\
         curl -fsSL {url} -o \"$f\" || {{ echo \"could not fetch {url}\" >&2; exit 1; }}\n\
         {shell} \"$f\" {args} </dev/null || exit $?\n{linger}}}\n",
        url = quote(url),
        linger = if services { LINGER } else { "" },
    )
}

/// Runs `script` on `destination`, or on this computer when `None`.
pub(crate) fn run_on(ssh: &Ssh, destination: Option<&str>, script: &str) -> Result<Output, String> {
    match destination {
        Some(destination) => ssh.run(destination, script),
        None => ssh.run_here(script),
    }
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

/// gasho-daemon on `destination` (this computer when `None`). It is registered with gasho-hub after ([`register`]).
pub fn daemon(ssh: &Ssh, destination: Option<&str>) -> Result<Vec<String>, String> {
    let script = fetch_and_run(&format!("{RELEASES}/daemon/install.sh"), "", true);
    outcome(&run_on(ssh, destination, &script)?)
}

/// gasho-hub on `destination` (this computer when `None`). The installer does not look at gasho-web, which an older
/// install.sh puts in after it.
pub fn hub(ssh: &Ssh, destination: Option<&str>) -> Result<Vec<String>, String> {
    let script = fetch_and_run(&format!("{RELEASES}/hub/install.sh"), "", true);
    let mut output = run_on(ssh, destination, &script)?;
    if only_gasho_web_failed(&output) {
        // The script ended before it saw to lingering.
        output = run_on(ssh, destination, &format!("{{\n{LINGER}}}\n"))?;
    }
    outcome(&output)
}

/// Whether an install.sh of gasho-hub from before 4rtofl/Gasho.Hub#411 put gasho-hub in and failed only on gasho-web,
/// which it puts in after: it says so, and ends with 1.
fn only_gasho_web_failed(output: &Output) -> bool {
    !output.status.success()
        && String::from_utf8_lossy(&output.stderr).lines().any(|line| {
            line.starts_with("gasho-hub install.sh: gasho-hub ")
                && line.contains(" は入りましたが、画面はまだ入っていません")
        })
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

/// A registration code of gasho-hub on `hub` (this computer when `None`): good for one registration, for 10 minutes.
pub fn pair_code(ssh: &Ssh, hub: Option<&str>) -> Result<String, String> {
    let _one_at_a_time = PAIRING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let output = run_on(ssh, hub, &command_script("gasho-hub", "pair"))?;
    outcome(&output).map_err(|why| format!("gasho-hub pair: {why}"))?;
    parse_code(&String::from_utf8_lossy(&output.stdout))
        .ok_or_else(|| "gasho-hub pair が登録コードを出しませんでした".to_owned())
}

/// Registers the gasho-daemon on `destination` (this computer when `None`) with gasho-hub on `hub` (this computer when
/// `None`), at `server`.
pub fn register(ssh: &Ssh, destination: Option<&str>, hub: Option<&str>, server: &str) -> Result<Vec<String>, String> {
    let code = pair_code(ssh, hub)?;
    let args = format!("register --server {} --code {}", quote(server), quote(&code));
    let script = command_script("gasho-daemon", &args);
    outcome(&run_on(ssh, destination, &script)?)
}

/// Senju on `destination` (this computer when `None`, but for Windows: [`release::senju_windows`]), registered with
/// gasho-hub on `hub` (this computer when `None`), at `server`.
pub fn senju(ssh: &Ssh, destination: Option<&str>, hub: Option<&str>, server: &str) -> Result<Vec<String>, String> {
    let code = pair_code(ssh, hub)?;
    let args = format!("--server {} --code {}", quote(server), quote(&code));
    let script = fetch_and_run(&format!("{RELEASES}/senju/install.sh"), &args, false);
    outcome(&run_on(ssh, destination, &script)?)
}

/// Claude Code on `destination` (this computer when `None`). Someone logs in to it after, at a terminal
/// ([`crate::terminal::login`]).
pub fn claude(ssh: &Ssh, destination: Option<&str>) -> Result<Vec<String>, String> {
    let script = fetch_and_run_with("bash", CLAUDE, "", false);
    outcome(&run_on(ssh, destination, &script)?)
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
        Job::Daemon { target, .. } => Ended::Finished(daemon(ssh, target.name())),
        Job::Hub { target, .. } => Ended::Finished(hub(ssh, target.name())),
        Job::Register { target, hub, .. } => Ended::Finished(register_with(ssh, target.name(), hub)),
        Job::Gpui { hub } => Ended::Finished(gpui(ssh, hub)),
        Job::Senju { target, hub, .. } => Ended::Finished(senju_on(ssh, target.name(), hub)),
    }
}

/// Registers the gasho-daemon on `destination` (this computer when `None`) with gasho-hub on `hub`, at the address
/// `destination` reaches it.
fn register_with(ssh: &Ssh, destination: Option<&str>, hub: &Target) -> Result<Vec<String>, String> {
    let server = server(ssh, hub, destination)?;
    register(ssh, destination, hub.name(), &server)
}

/// Gasho.GPUI on this computer, registered with gasho-hub on `hub`.
fn gpui(ssh: &Ssh, hub: &Target) -> Result<Vec<String>, String> {
    let server = server(ssh, hub, None)?;
    release::gpui(ssh, hub.name(), &server)
}

/// Senju on `destination`, or on this computer when `None`, registered with gasho-hub on `hub`.
fn senju_on(ssh: &Ssh, destination: Option<&str>, hub: &Target) -> Result<Vec<String>, String> {
    let server = server(ssh, hub, destination)?;
    match destination {
        None if cfg!(windows) => release::senju_windows(ssh, hub.name(), &server),
        destination => senju(ssh, destination, hub.name(), &server),
    }
}

/// Runs a job of the dashboard: it waits on ssh and the network, so not on the window's thread.
pub fn run_dashboard(ssh: &Ssh, job: &dashboard::Job) -> dashboard::Ended {
    use dashboard::{Ended, Job};
    fn name(destination: &Option<Destination>) -> Option<&str> {
        destination.as_ref().map(|d| d.name.as_str())
    }
    let needs_hub = |hub: &Option<Target>| hub.clone().ok_or_else(|| dashboard::NO_HUB.to_owned());
    match job {
        Job::Read {
            destination: Some(destination),
            ..
        } => Ended::Read(status::read(ssh, &destination.name)),
        Job::Read { destination: None, .. } => Ended::Read(status::read_here(ssh)),
        Job::Install {
            column,
            destination,
            hub,
            ..
        } => Ended::Finished(match column {
            Column::Daemon => daemon(ssh, name(destination)),
            Column::Claude => claude(ssh, name(destination)),
            Column::Desktop => needs_hub(hub).and_then(|hub| gpui(ssh, &hub)),
            Column::Senju => needs_hub(hub).and_then(|hub| senju_on(ssh, name(destination), &hub)),
            // The dashboard has no 「インストール」 of gasho-hub: it is on one machine, put there by the first run.
            Column::Hub => Err("Hub はダッシュボードからは入れられません".to_owned()),
        }),
        Job::Register { destination, hub, .. } => Ended::Finished(register_with(ssh, name(destination), hub)),
        Job::Check => Ended::Checked(update::check(
            RELEASES,
            update::INSTALLER_RELEASES,
            env!("CARGO_PKG_VERSION"),
        )),
        Job::Update {
            column,
            destination,
            to,
            ..
        } => Ended::Finished(update::run(ssh, RELEASES, *column, name(destination), to)),
        Job::UpdateInstaller { version } => Ended::Finished(self_update::update(version).map(|()| Vec::new())),
    }
}
