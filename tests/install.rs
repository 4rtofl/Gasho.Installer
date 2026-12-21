// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! 完了の条件 4, as ssh runs the work: a failure on one machine is that machine's, and the work on the others goes on.
//! And the updates of the dashboard (4rtofl/Gasho.Epic#1120): each runs the program's own update on its machine, as
//! Gasho's screen updates it, and one that fails is that machine's (完了の条件 4). An ssh of the test's own stands in
//! for the system's: it keeps the script it is given, and answers as a machine would.
#![cfg(unix)]

mod common;

use std::fs;
use std::path::Path;

use gasho_installer::dashboard::Column;
use gasho_installer::install;
use gasho_installer::ssh::Ssh;
use gasho_installer::update::{self, Program};

/// An ssh that keeps the script given for a destination in `<dir>/<destination>.sh`. "bad" fails as curl does when
/// install.sh is not there, "hub-box" answers `gasho-hub pair` with a code, and "no-linger" says that its services
/// stop at logout.
fn ssh(dir: &Path) -> Ssh {
    let program = dir.join("ssh");
    common::program(
        &program,
        &format!(
            r#"#!/bin/sh
while [ "$1" != "--" ]; do shift; done
dest=$2
cat > '{dir}'/"$dest".sh
case "$dest" in
  bad) echo "curl: (22) The requested URL returned error: 404" >&2; exit 22 ;;
  hub-box) echo "registration code: ABCD-EF23"; echo "valid until 12:10 (single use)" ;;
  no-linger) echo "gasho-installer: linger=no" ;;
esac
"#,
            dir = dir.display()
        ),
    );
    Ssh {
        program,
        ..Ssh::default()
    }
}

#[test]
fn a_failure_on_one_machine_is_its_own_and_the_others_go_on() {
    let dir = common::folder("install-daemon");
    let ssh = ssh(&dir);

    let (bad, good) = std::thread::scope(|s| {
        let bad = s.spawn(|| install::daemon(&ssh, Some("bad")));
        let good = s.spawn(|| install::daemon(&ssh, Some("good")));
        (bad.join().unwrap(), good.join().unwrap())
    });

    let why = bad.unwrap_err();
    assert!(why.contains("404"), "{why}");
    assert_eq!(good, Ok(vec![]));
    let sent = fs::read_to_string(dir.join("good.sh")).unwrap();
    assert!(sent.contains("https://gasho.4rtofl.org/daemon/install.sh"), "{sent}");
}

#[test]
fn a_machine_whose_services_stop_at_logout_says_so() {
    let ssh = ssh(&common::folder("install-linger"));
    let warnings = install::daemon(&ssh, Some("no-linger")).unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("loginctl enable-linger"), "{warnings:?}");
}

#[test]
fn a_daemon_registers_with_a_code_of_the_hub() {
    let dir = common::folder("install-register");
    let ssh = ssh(&dir);

    install::register(&ssh, Some("studio"), "hub-box", "http://hub-box.lan:7740").unwrap();

    let sent = fs::read_to_string(dir.join("studio.sh")).unwrap();
    assert!(
        sent.contains("register --server 'http://hub-box.lan:7740' --code 'ABCD-EF23'"),
        "{sent}"
    );
}

#[test]
fn an_update_runs_the_programs_own_update_on_its_machine() {
    let dir = common::folder("install-update");
    let ssh = ssh(&dir);
    let to = |program: Program, version: &str| vec![(program, version.to_owned())];

    // gasho-daemon updates itself as from Gasho's screen (daemon.update), and waits for its trial.
    let daemon = update::run(
        &ssh,
        install::RELEASES,
        Column::Daemon,
        Some("good"),
        &to(Program::Daemon, "1.111.0"),
    );
    assert_eq!(daemon, Ok(vec![]));
    let sent = fs::read_to_string(dir.join("good.sh")).unwrap();
    assert!(sent.contains(r#"/.local/bin/gasho-daemon" update '1.111.0'"#), "{sent}");

    // gasho-hub, then gasho-web, each switched to its version on trial as an update is.
    let both = [
        (Program::Hub, "1.111.0".to_owned()),
        (Program::Web, "1.111.1".to_owned()),
    ];
    assert_eq!(
        update::run(&ssh, install::RELEASES, Column::Hub, Some("studio"), &both),
        Ok(vec![])
    );
    let sent = fs::read_to_string(dir.join("studio.sh")).unwrap();
    let hub = sent.find(r#"/.local/bin/gasho-hub" service use '1.111.0'"#);
    let web = sent.find(r#"/.local/bin/gasho-web" service use '1.111.1'"#);
    assert!(hub.is_some() && web.is_some() && hub < web, "{sent}");

    // Senju's install.sh without a code updates the gasho-senju registered before, which keeps its registration.
    let senju = update::run(
        &ssh,
        install::RELEASES,
        Column::Senju,
        Some("mini"),
        &to(Program::Senju, "1.111.0"),
    );
    assert_eq!(senju, Ok(vec![]));
    let sent = fs::read_to_string(dir.join("mini.sh")).unwrap();
    assert!(sent.contains("https://gasho.4rtofl.org/senju/install.sh"), "{sent}");
    assert!(!sent.contains("--code"), "{sent}");

    let why = update::run(
        &ssh,
        install::RELEASES,
        Column::Daemon,
        Some("bad"),
        &to(Program::Daemon, "1.111.0"),
    )
    .unwrap_err();
    assert!(why.contains("404"), "{why}");
}
