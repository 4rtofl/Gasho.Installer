// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! 完了の条件 4, as ssh runs the work: a failure on one machine is that machine's, and the work on the others goes on.
//! And the updates of the dashboard (4rtofl/Gasho.Epic#1120): each runs the program's own update on its machine, as
//! Gasho's screen updates it, and one that fails is that machine's (完了の条件 4). An ssh of the test's own stands in
//! for the system's: it keeps the script it is given, and answers as a machine would.
//!
//! And the work of this computer (4rtofl/Gasho.Epic#1190): it runs with this computer's sh, without ssh (完了の条件 1),
//! and with gasho-hub on this computer, the codes come from it, and each machine registers where it reaches it (2).
//!
//! And where the machines register (4rtofl/Gasho.Epic#1496): with gasho-hub, at its own port. An address of this
//! computer's that a machine cannot register at stops before a code is made (4rtofl/Gasho.Epic#1190).
//!
//! And gasho-hub without gasho-web (4rtofl/Gasho.Epic#1020): gasho-hub alone goes in (1) and is updated (3), and one
//! whose install.sh still puts gasho-web in after it is in all the same when gasho-web did not go in.
#![cfg(unix)]

mod common;

use std::fs;
use std::path::Path;

use gasho_installer::dashboard::{self, Column};
use gasho_installer::flow::{Job, RowId, Target};
use gasho_installer::hosts::Destination;
use gasho_installer::install::{self, Ended};
use gasho_installer::ssh::Ssh;
use gasho_installer::update::{self, Program};

/// An ssh that keeps the script given for a destination in `<dir>/<destination>.sh`, and says its connection comes
/// from 192.168.10.5 (`SSH_CONNECTION`), or from what [`seen_as`] wrote. "bad" fails as curl does when install.sh is
/// not there, "hub-box" answers `gasho-hub pair` with a code, and "no-linger" says that its services stop at logout.
/// This computer's sh is the test's own too: it adds each script to `<dir>/here.sh`, and answers `gasho-hub pair` with
/// a code.
fn ssh(dir: &Path) -> Ssh {
    let program = dir.join("ssh");
    common::program(
        &program,
        &format!(
            r#"#!/bin/sh
seen=seen
while [ "$1" != "--" ]; do
  [ "$1" = AddressFamily=inet ] && seen=seen-over-ipv4
  shift
done
dest=$2
cat > '{dir}'/"$dest".sh
if grep -q SSH_CONNECTION '{dir}'/"$dest".sh; then
  from=192.168.10.5
  if [ -f '{dir}'/"$dest".seen ]; then
    [ -f '{dir}'/"$dest".$seen ] || {{ echo "ssh: Could not resolve hostname $dest" >&2; exit 255; }}
    from=$(cat '{dir}'/"$dest".$seen)
  fi
  echo "connection=$from 52344 192.168.10.20 22"
fi
case "$dest" in
  bad) echo "curl: (22) The requested URL returned error: 404" >&2; exit 22 ;;
  hub-box) echo "registration code: ABCD-EF23"; echo "valid until 12:10 (single use)" ;;
  no-linger) echo "gasho-installer: linger=no" ;;
  # The install.sh of a gasho-hub from before 4rtofl/Gasho.Hub#411, which puts gasho-hub in and fails on gasho-web.
  old-hub)
    if grep -q install.sh '{dir}'/"$dest".sh; then
      echo "gasho-web install.sh: Gasho.Web は終わりました" >&2
      echo "gasho-hub install.sh: gasho-hub 1.110.3 は入りましたが、画面はまだ入っていません。curl -fsSL https://gasho.4rtofl.org/web/install.sh | sh で入れてください。" >&2
      exit 1
    fi
    echo "gasho-installer: linger=no" ;;
esac
"#,
            dir = dir.display()
        ),
    );
    let shell = dir.join("sh");
    common::program(
        &shell,
        &format!(
            r#"#!/bin/sh
script=$(cat)
printf '%s\n' "$script" >> '{dir}'/here.sh
case "$script" in
  *'gasho-hub" pair'*) echo "registration code: HERE-2345" ;;
esac
"#,
            dir = dir.display()
        ),
    );
    Ssh {
        program,
        shell,
        ..Ssh::default()
    }
}

/// The ssh of [`ssh`] says that its connection to `name` comes from `address`, and the one over IPv4 alone from
/// `over_ipv4`; without that, `name` has no IPv4 address to connect to.
fn seen_as(dir: &Path, name: &str, address: &str, over_ipv4: Option<&str>) {
    fs::write(dir.join(format!("{name}.seen")), address).unwrap();
    if let Some(address) = over_ipv4 {
        fs::write(dir.join(format!("{name}.seen-over-ipv4")), address).unwrap();
    }
}

/// The registration of the gasho-daemon on `name`, and Senju's work there, with gasho-hub on this computer.
fn registering_here(name: &str) -> [Job; 2] {
    [
        Job::Register {
            row: RowId::Machine(0),
            target: Target::Remote(destination(name)),
            hub: Target::Here,
        },
        Job::Senju {
            row: RowId::Machine(0),
            target: Target::Remote(destination(name)),
            hub: Target::Here,
        },
    ]
}

fn destination(name: &str) -> Destination {
    Destination {
        name: name.into(),
        user: "dev".into(),
        hostname: format!("{name}.lan"),
        port: 22,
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

/// Step 2's 「インストール」 on `machine`.
fn hub_job(machine: &str) -> Job {
    Job::Hub {
        row: RowId::Machine(0),
        target: Target::Remote(destination(machine)),
    }
}

#[test]
fn gasho_hub_alone_is_put_in() {
    let dir = common::folder("install-hub");
    let ssh = ssh(&dir);
    assert_eq!(install::run(&ssh, &hub_job("studio")), Ended::Finished(Ok(vec![])));
    let sent = fs::read_to_string(dir.join("studio.sh")).unwrap();
    assert!(sent.contains("https://gasho.4rtofl.org/hub/install.sh"), "{sent}");
    assert!(!sent.contains("web"), "{sent}");
}

#[test]
fn a_hub_whose_old_install_sh_could_not_put_gasho_web_in_is_in() {
    let ssh = ssh(&common::folder("install-old-hub"));
    let Ended::Finished(Ok(notes)) = install::run(&ssh, &hub_job("old-hub")) else {
        panic!("gasho-hub is in");
    };
    // What follows gasho-hub's install.sh is still seen to, and nothing is said of gasho-web.
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("loginctl enable-linger"), "{notes:?}");

    // gasho-hub itself not going in is a failure.
    let Ended::Finished(Err(why)) = install::run(&ssh, &hub_job("bad")) else {
        panic!("gasho-hub is not in");
    };
    assert!(why.contains("404"), "{why}");
}

/// gasho-web, at 7740, answers a registration with 404: only gasho-hub, at 7742, takes one.
#[test]
fn a_daemon_registers_with_a_code_of_the_hub() {
    let dir = common::folder("install-register");
    let ssh = ssh(&dir);
    let registered = |machine: &str| {
        let sent = fs::read_to_string(dir.join(format!("{machine}.sh"))).unwrap();
        assert!(
            sent.contains("register --server 'http://hub-box.lan:7742' --code 'ABCD-EF23'"),
            "{sent}"
        );
    };

    let first_run = Job::Register {
        row: RowId::Machine(0),
        target: Target::Remote(destination("studio")),
        hub: Target::Remote(destination("hub-box")),
    };
    assert_eq!(install::run(&ssh, &first_run), Ended::Finished(Ok(vec![])));
    registered("studio");

    let from_dashboard = dashboard::Job::Register {
        row: RowId::Machine(0),
        destination: Some(destination("attic")),
        hub: Target::Remote(destination("hub-box")),
    };
    assert_eq!(
        install::run_dashboard(&ssh, &from_dashboard),
        dashboard::Ended::Finished(Ok(vec![]))
    );
    registered("attic");
}

#[test]
fn senju_registers_with_a_code_of_the_hub() {
    let dir = common::folder("install-senju");
    let ssh = ssh(&dir);
    let registered = |machine: &str| {
        let sent = fs::read_to_string(dir.join(format!("{machine}.sh"))).unwrap();
        assert!(sent.contains("https://gasho.4rtofl.org/senju/install.sh"), "{sent}");
        assert!(
            sent.contains("--server 'http://hub-box.lan:7742' --code 'ABCD-EF23'"),
            "{sent}"
        );
    };

    let first_run = Job::Senju {
        row: RowId::Machine(0),
        target: Target::Remote(destination("mini")),
        hub: Target::Remote(destination("hub-box")),
    };
    assert_eq!(install::run(&ssh, &first_run), Ended::Finished(Ok(vec![])));
    registered("mini");

    let from_dashboard = dashboard::Job::Install {
        row: RowId::Machine(0),
        column: Column::Senju,
        destination: Some(destination("attic")),
        hub: Some(Target::Remote(destination("hub-box"))),
    };
    assert_eq!(
        install::run_dashboard(&ssh, &from_dashboard),
        dashboard::Ended::Finished(Ok(vec![]))
    );
    registered("attic");
}

#[test]
fn the_work_of_this_computer_runs_with_its_own_sh_without_ssh() {
    let dir = common::folder("install-here");
    let ssh = ssh(&dir);

    for job in [
        Job::Daemon {
            row: RowId::Here,
            target: Target::Here,
        },
        Job::Hub {
            row: RowId::Here,
            target: Target::Here,
        },
    ] {
        assert_eq!(install::run(&ssh, &job), Ended::Finished(Ok(vec![])));
    }

    let ran = fs::read_to_string(dir.join("here.sh")).unwrap();
    assert!(ran.contains("https://gasho.4rtofl.org/daemon/install.sh"), "{ran}");
    assert!(ran.contains("https://gasho.4rtofl.org/hub/install.sh"), "{ran}");
    // ssh was given nothing to run.
    let mut files: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(files, ["here.sh", "sh", "ssh"]);
}

#[test]
fn with_gasho_hub_here_its_codes_come_from_here_and_each_registers_where_it_reaches_it() {
    let dir = common::folder("install-hub-here");
    let ssh = ssh(&dir);

    // A machine registers with gasho-hub at the address its ssh connection from this computer comes from.
    let register = Job::Register {
        row: RowId::Machine(0),
        target: Target::Remote(destination("studio")),
        hub: Target::Here,
    };
    assert_eq!(install::run(&ssh, &register), Ended::Finished(Ok(vec![])));
    let sent = fs::read_to_string(dir.join("studio.sh")).unwrap();
    assert!(
        sent.contains("register --server 'http://192.168.10.5:7742' --code 'HERE-2345'"),
        "{sent}"
    );

    let senju = Job::Senju {
        row: RowId::Machine(1),
        target: Target::Remote(destination("mini")),
        hub: Target::Here,
    };
    assert_eq!(install::run(&ssh, &senju), Ended::Finished(Ok(vec![])));
    let sent = fs::read_to_string(dir.join("mini.sh")).unwrap();
    assert!(sent.contains("https://gasho.4rtofl.org/senju/install.sh"), "{sent}");
    assert!(
        sent.contains("--server 'http://192.168.10.5:7742' --code 'HERE-2345'"),
        "{sent}"
    );

    // This computer's gasho-daemon registers with it at 127.0.0.1.
    let here = Job::Register {
        row: RowId::Here,
        target: Target::Here,
        hub: Target::Here,
    };
    assert_eq!(install::run(&ssh, &here), Ended::Finished(Ok(vec![])));
    let ran = fs::read_to_string(dir.join("here.sh")).unwrap();
    assert_eq!(ran.matches(r#"/.local/bin/gasho-hub" pair"#).count(), 3, "{ran}");
    assert!(
        ran.contains("register --server 'http://127.0.0.1:7742' --code 'HERE-2345'"),
        "{ran}"
    );

    // gasho-hub's server, as Gasho.GPUI on this computer reaches it.
    assert_eq!(
        install::server(&ssh, &Target::Here, None),
        Ok("http://127.0.0.1:7742".to_owned())
    );
}

/// gasho-daemon registers over http with no public IP address, a link-local IPv6 address needs the name of an interface
/// that a URL cannot have, and a loopback one is the machine itself, whatever listens there.
#[test]
fn a_machine_that_cannot_register_where_it_sees_this_computer_says_why_and_no_code_is_made() {
    for (address, over_ipv4, shown) in [
        ("203.0.113.5", None, "203.0.113.5"),
        ("100.128.0.1", None, "100.128.0.1"),
        ("2001:db8::5", None, "2001:db8::5"),
        ("2001:db8::5", Some("203.0.113.5"), "203.0.113.5"),
        ("::ffff:203.0.113.5", None, "203.0.113.5"),
        ("fe80::1%eth0", None, "fe80::1%eth0"),
        ("fe80::1", None, "fe80::1"),
        ("127.0.0.1", None, "127.0.0.1"),
        ("::1", Some("127.0.0.1"), "127.0.0.1"),
    ] {
        let dir = common::folder("install-not-registered");
        let ssh = ssh(&dir);
        seen_as(&dir, "studio", address, over_ipv4);

        for job in registering_here("studio") {
            let Ended::Finished(Err(why)) = install::run(&ssh, &job) else {
                panic!("{address}: {job:?} went on");
            };
            assert!(why.contains("studio") && why.contains(shown), "{address}: {why}");
            assert!(why.contains("~/.ssh/config の HostName"), "{address}: {why}");
        }
        // No code of gasho-hub's was made, and nothing ran on the machine but the question of its connection.
        assert!(!dir.join("here.sh").exists(), "{address}");
        let sent = fs::read_to_string(dir.join("studio.sh")).unwrap();
        assert!(!sent.contains("gasho-daemon") && !sent.contains("install.sh"), "{sent}");
    }
}

#[test]
fn a_machine_registers_at_the_address_it_sees_this_computer_at_or_at_its_ipv4_one() {
    for (address, over_ipv4, server) in [
        ("10.0.0.5", None, "http://10.0.0.5:7742"),
        ("172.16.0.5", None, "http://172.16.0.5:7742"),
        ("169.254.1.5", None, "http://169.254.1.5:7742"),
        ("100.64.0.5", None, "http://100.64.0.5:7742"),
        ("fd00::5", None, "http://[fd00::5]:7742"),
        ("fd7a:115c:a1e0::5", None, "http://[fd7a:115c:a1e0::5]:7742"),
        ("::ffff:192.168.10.5", None, "http://192.168.10.5:7742"),
        // A name of the LAN's (`studio.local`) can lead to these first.
        ("fe80::1%en0", Some("192.168.10.5"), "http://192.168.10.5:7742"),
        ("2001:db8::5", Some("192.168.10.5"), "http://192.168.10.5:7742"),
    ] {
        let dir = common::folder("install-registered-at");
        let ssh = ssh(&dir);
        seen_as(&dir, "studio", address, over_ipv4);

        for job in registering_here("studio") {
            assert_eq!(install::run(&ssh, &job), Ended::Finished(Ok(vec![])), "{address}");
            let sent = fs::read_to_string(dir.join("studio.sh")).unwrap();
            assert!(
                sent.contains(&format!("--server '{server}' --code 'HERE-2345'")),
                "{address}: {sent}"
            );
        }
    }
}

/// sshd says UNKNOWN where its connection is no socket (behind a ProxyCommand of some kinds).
#[test]
fn a_machine_whose_connection_has_no_address_says_so_and_no_code_is_made() {
    let dir = common::folder("install-no-address");
    let ssh = ssh(&dir);
    seen_as(&dir, "studio", "UNKNOWN", None);
    for job in registering_here("studio") {
        let Ended::Finished(Err(why)) = install::run(&ssh, &job) else {
            panic!("{job:?} went on");
        };
        assert!(why.contains("住所が分かりません"), "{why}");
    }
    assert!(!dir.join("here.sh").exists());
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

    // gasho-hub switches to its version on trial as an update is, and nothing else runs.
    let hub = update::run(
        &ssh,
        install::RELEASES,
        Column::Hub,
        Some("studio"),
        &to(Program::Hub, "1.111.0"),
    );
    assert_eq!(hub, Ok(vec![]));
    let sent = fs::read_to_string(dir.join("studio.sh")).unwrap();
    assert!(
        sent.contains(r#""$HOME/.local/bin/gasho-hub" service use '1.111.0'"#),
        "{sent}"
    );
    assert_eq!(sent.matches("/.local/bin/").count(), 1, "{sent}");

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
