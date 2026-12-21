// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! 完了の条件 4 and 5, in the rows the steps show: a failure on one machine shows on its row while the work on the
//! others goes on, and a Windows machine is not a row of 1 (Daemon) or 2 (Hub).

use gasho_installer::flow::{Action, Flow, Job, RowId, Step, Tone};
use gasho_installer::hosts::Destination;
use gasho_installer::system::{self, Os, System};

fn linux() -> System {
    System {
        os: Os::Linux,
        arch: "x86_64".into(),
        name: "Ubuntu 24.04".into(),
        desktop: false,
    }
}

fn windows() -> System {
    System {
        os: Os::Windows,
        arch: "x86_64".into(),
        name: "Windows".into(),
        desktop: true,
    }
}

fn mac() -> System {
    System {
        os: Os::Mac,
        arch: "arm64".into(),
        name: "macOS 15.5".into(),
        desktop: true,
    }
}

fn destination(name: &str) -> Destination {
    Destination {
        name: name.into(),
        user: "dev".into(),
        hostname: format!("{name}.lan"),
        port: 22,
    }
}

/// A flow on a Mac with `machines`, each connected.
fn connected(machines: &[(&str, System)]) -> Flow {
    let mut flow = Flow::new(mac());
    for (name, system) in machines {
        let machine = flow.add(destination(name));
        assert!(matches!(flow.connect(machine), Some(Job::Probe { .. })));
        flow.probed(machine, Ok(system.clone()));
    }
    flow
}

fn names(flow: &Flow, step: Step) -> Vec<String> {
    flow.rows(step).into_iter().map(|row| row.name).collect()
}

fn action(flow: &Flow, step: Step, machine: usize) -> Action {
    let rows = flow.rows(step);
    rows.into_iter()
        .find(|row| row.id == RowId::Machine(machine))
        .unwrap()
        .action
}

#[test]
fn a_windows_machine_is_not_a_row_of_daemon_or_hub() {
    let flow = connected(&[("studio", linux()), ("winbox", windows())]);
    assert_eq!(names(&flow, Step::Daemon), ["studio"]);
    assert_eq!(names(&flow, Step::Hub), ["studio"]);
    assert_eq!(flow.left_out(Step::Daemon), ["winbox"]);
    // Senju says why it does not go on it.
    assert!(matches!(action(&flow, Step::Senju, 1), Action::Unavailable(_)));
}

#[test]
fn a_machine_whose_answer_is_windows_is_windows() {
    // cmd.exe and PowerShell, which Windows's OpenSSH server runs a command with, have no sh.
    let cmd = "'sh' is not recognized as an internal or external command,\r\noperable program or batch file.\r\n";
    assert_eq!(system::parse_probe(false, "", cmd).unwrap().os, Os::Windows);
    // The same in Japanese: cmd.exe's in the console's code page (CP932: 'sh' は、内部コマンド…), PowerShell's in UTF-8.
    let cmd_ja = String::from_utf8_lossy(b"'sh' \x82\xcd\x81A\x93\xe0\x95\x94\x83R\x83}\x83\x93\x83h\r\n");
    assert_eq!(system::parse_probe(false, "", &cmd_ja).unwrap().os, Os::Windows);
    let powershell_ja = "sh : 用語 'sh' は、コマンドレット、関数、スクリプト ファイル、または操作可能なプログラムの名前として認識されません。\r\n";
    assert_eq!(system::parse_probe(false, "", powershell_ja).unwrap().os, Os::Windows);
    // A Unix shell without sh says so without the quotes: not Windows.
    assert!(system::parse_probe(false, "", "bash: sh: command not found\n").is_err());
    // Git for Windows's sh, when it is on the PATH.
    let git_bash = "kernel=MINGW64_NT-10.0-22631\narch=x86_64\n";
    assert_eq!(system::parse_probe(true, git_bash, "").unwrap().os, Os::Windows);
    let ubuntu = "kernel=Linux\narch=x86_64\nname=Ubuntu 24.04\ndesktop=no\n";
    assert_eq!(system::parse_probe(true, ubuntu, ""), Ok(linux()));
}

#[test]
fn a_failure_on_one_machine_shows_on_its_row_and_the_others_go_on() {
    let mut flow = connected(&[("studio", linux()), ("gpu-box", linux())]);
    let studio = flow.install(Step::Daemon, RowId::Machine(0)).unwrap();
    let gpu_box = flow.install(Step::Daemon, RowId::Machine(1)).unwrap();

    let next = flow.finished(&studio, Err("curl: (22) The requested URL returned error: 404".into()));
    assert!(next.is_empty());

    let rows = flow.rows(Step::Daemon);
    assert_eq!(rows[0].action, Action::Retry);
    assert!(
        rows[0]
            .lines
            .iter()
            .any(|line| line.tone == Tone::Error && line.text.contains("404"))
    );
    assert_eq!(rows[1].action, Action::Installing);
    assert!(!flow.ready(Step::Daemon));

    flow.finished(&gpu_box, Ok(vec![]));
    assert_eq!(action(&flow, Step::Daemon, 1), Action::Installed);
    assert!(flow.ready(Step::Daemon));
}

#[test]
fn a_registration_failing_on_one_machine_leaves_the_others_registering() {
    let mut flow = connected(&[("studio", linux()), ("gpu-box", linux())]);
    for machine in 0..2 {
        let job = flow.install(Step::Daemon, RowId::Machine(machine)).unwrap();
        assert!(flow.finished(&job, Ok(vec![])).is_empty());
    }
    let hub = flow.install(Step::Hub, RowId::Machine(0)).unwrap();
    // gasho-hub goes on one machine only.
    assert_eq!(action(&flow, Step::Hub, 1), Action::Locked);

    let registers = flow.finished(&hub, Ok(vec![]));
    assert_eq!(registers.len(), 2);
    flow.finished(&registers[0], Err("could not register".into()));

    let rows = flow.rows(Step::Hub);
    assert!(rows[0].lines.iter().any(|line| line.tone == Tone::Error));
    assert!(rows[1].lines.iter().any(|line| line.tone == Tone::Muted));
    assert!(rows[1].lines.iter().all(|line| line.tone != Tone::Error));

    flow.finished(&registers[1], Ok(vec![]));
    assert!(
        flow.rows(Step::Hub)[1]
            .lines
            .iter()
            .any(|line| line.tone == Tone::Success)
    );
    assert!(flow.ready(Step::Hub));
}

#[test]
fn the_dashboard_keeps_the_machines_ssh_reached_and_the_one_the_hub_went_on() {
    let mut flow = connected(&[("studio", linux()), ("gpu-box", linux())]);
    // Listed, never connected to.
    flow.add(destination("old-box"));
    let failed = flow.add(destination("gone"));
    flow.connect(failed);
    flow.probed(failed, Err("ssh: Could not resolve hostname gone".into()));
    let hub = flow.install(Step::Hub, RowId::Machine(0)).unwrap();
    flow.finished(&hub, Ok(vec![]));

    assert_eq!(flow.reached(), ["studio", "gpu-box"]);
    assert_eq!(flow.hub().map(|hub| hub.name.as_str()), Some("studio"));
}
