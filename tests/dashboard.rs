// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! 完了の条件 of the dashboard (4rtofl/Gasho.Epic#1119): each machine's programs and their versions in the table (1), a
//! gasho-daemon put on a machine added and registered with gasho-hub (2, as far as the work it starts), 「—」 where a
//! program does not go (3), a destination ssh has not connected to (4), and a machine that cannot be read or whose work
//! failed, on its own row (5).
//!
//! And those of its updates (4rtofl/Gasho.Epic#1120): the old cells marked with the new version after 「更新を調べる」
//! (1), the updates one at a time until each is the new version (2, as far as the work they start), that all are the
//! latest (3), an update that fails on its own cell (4), Gasho.GPUI not replaced while it replaces itself (5), and the
//! installer's new release (6).
//!
//! And those of the installer's own update (4rtofl/Gasho.Epic#1199), as far as the table goes: 「更新する」 (1), its
//! failure (2), and 「開く」 where it cannot replace itself (4). The rest are in tests/self_update.rs.
//!
//! And gasho-hub on this computer (4rtofl/Gasho.Epic#1190): Gasho.GPUI, Senju and gasho-daemon go in and register with
//! it (2, as far as the work they start).

mod common;

use gasho_installer::dashboard::{self, Band, Cell, Column, Dashboard, Ended, Job};
use gasho_installer::flow::{RowId, Target, Tone};
use gasho_installer::hosts::{AddError, Destination};
use gasho_installer::status::{Claude, Status};
use gasho_installer::system::{Os, System};
use gasho_installer::update::{Latest, NewInstaller, Program, Way};

fn linux(desktop: bool) -> System {
    System {
        os: Os::Linux,
        arch: "x86_64".into(),
        name: "Ubuntu 24.04".into(),
        desktop,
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

fn windows() -> System {
    System {
        os: Os::Windows,
        arch: "x86_64".into(),
        name: "Windows".into(),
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

/// Nothing of Gasho on it.
fn bare(system: System) -> Status {
    Status {
        system,
        hub: None,
        daemon: None,
        gpui: None,
        senju: None,
        claude: None,
    }
}

fn claude(logged_in: bool) -> Option<Claude> {
    Some(Claude {
        version: "2.1.11".into(),
        path: "/home/dev/.local/bin/claude".into(),
        logged_in,
    })
}

/// Reads `row` as having `status`.
fn read(dashboard: &mut Dashboard, row: RowId, status: Status) {
    let job = dashboard.read(row).expect("a read of the row");
    assert!(dashboard.finished(&job, Ended::Read(Ok(status))).is_empty());
}

fn cells(dashboard: &Dashboard, row: RowId) -> Vec<Cell> {
    let rows = dashboard.rows();
    rows.into_iter().find(|r| r.id == row).unwrap().cells.to_vec()
}

fn installed(version: &str) -> Cell {
    Cell::Installed(version.into())
}

/// A cell with 「インストール」 in [`after_the_first_run`]: gasho-daemon on nas.
const TO_INSTALL: (RowId, Column) = (RowId::Machine(2), Column::Daemon);

/// The table after a first run that put gasho-hub and gasho-daemon on studio, gasho-daemon on gpu-box, and Gasho.GPUI
/// and Senju on this computer (a Mac), with nas and winbox reached but given nothing.
fn after_the_first_run() -> Dashboard {
    let mut dashboard = Dashboard::new(mac(), Some("studio".into()));
    for name in ["studio", "gpu-box", "nas", "winbox"] {
        dashboard.add(destination(name));
    }
    read(
        &mut dashboard,
        RowId::Here,
        Status {
            gpui: Some("1.110.0".into()),
            senju: Some("1.110.1".into()),
            ..bare(mac())
        },
    );
    read(
        &mut dashboard,
        RowId::Machine(0),
        Status {
            hub: Some("1.110.3".into()),
            daemon: Some("1.110.2".into()),
            claude: claude(true),
            ..bare(linux(false))
        },
    );
    read(
        &mut dashboard,
        RowId::Machine(1),
        Status {
            daemon: Some("1.110.2".into()),
            claude: claude(false),
            ..bare(linux(false))
        },
    );
    read(&mut dashboard, RowId::Machine(2), bare(linux(false)));
    read(&mut dashboard, RowId::Machine(3), bare(windows()));
    dashboard
}

#[test]
fn each_machine_shows_what_is_on_it_and_its_version() {
    let dashboard = after_the_first_run();
    let rows = dashboard.rows();
    assert_eq!(
        rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        ["このコンピューター", "studio", "gpu-box", "nas", "winbox"]
    );
    assert_eq!(rows[1].system.as_deref(), Some("Ubuntu 24.04 · x86_64"));
    assert_eq!(rows[1].address, "dev@studio.lan");

    // Hub, Daemon, Desktop アプリ, Senju, Claude Code.
    assert_eq!(
        cells(&dashboard, RowId::Here),
        [
            Cell::Unavailable,
            Cell::Install,
            installed("1.110.0"),
            installed("1.110.1"),
            Cell::Unavailable
        ]
    );
    assert_eq!(
        cells(&dashboard, RowId::Machine(0)),
        [
            installed("1.110.3"),
            installed("1.110.2"),
            Cell::Unavailable,
            Cell::Unavailable,
            installed("ログイン済み")
        ]
    );
    // Claude Code is in on gpu-box, with no one logged in.
    assert_eq!(
        cells(&dashboard, RowId::Machine(1))[Column::Claude.index()],
        Cell::Login
    );
    assert_eq!(dashboard.hub(), Some(Target::Remote(destination("studio"))));
}

#[test]
fn what_does_not_go_on_a_machine_is_a_dash() {
    let dashboard = after_the_first_run();
    let dash = |row: RowId, column: Column| cells(&dashboard, row)[column.index()] == Cell::Unavailable;

    // gasho-hub is on studio alone.
    assert!(dash(RowId::Here, Column::Hub));
    assert!(dash(RowId::Machine(1), Column::Hub));
    // Senju needs a desktop.
    assert!(dash(RowId::Machine(1), Column::Senju));
    // Gasho.GPUI goes on this computer alone.
    for machine in 0..4 {
        assert!(dash(RowId::Machine(machine), Column::Desktop));
    }
    // Claude Code goes where gasho-daemon is.
    assert!(dash(RowId::Machine(2), Column::Claude));
    assert!(dash(RowId::Here, Column::Claude));
    // A Windows machine takes neither gasho-hub nor gasho-daemon.
    assert!(dash(RowId::Machine(3), Column::Hub));
    assert!(dash(RowId::Machine(3), Column::Daemon));
    // nas, with nothing on it, takes gasho-daemon.
    assert_eq!(
        cells(&dashboard, RowId::Machine(2))[Column::Daemon.index()],
        Cell::Install
    );
}

#[test]
fn a_daemon_put_on_a_machine_added_is_registered_and_its_version_shows() {
    let mut dashboard = after_the_first_run();
    let row = dashboard.add(destination("build-01"));
    assert_eq!(row, RowId::Machine(4));
    // Until it is read, its row says it is connecting, and nothing can be put on it.
    assert_eq!(dashboard.rows()[5].system, None);
    assert!(dashboard.press(row, Column::Daemon).is_none());
    read(&mut dashboard, row, bare(linux(false)));

    let install = dashboard
        .press(row, Column::Daemon)
        .expect("「インストール」 of Daemon");
    assert!(matches!(
        &install,
        Job::Install { column: Column::Daemon, destination: Some(d), .. } if d.name == "build-01"
    ));
    assert_eq!(
        cells(&dashboard, row)[Column::Daemon.index()],
        Cell::Busy("インストール中")
    );

    let next = dashboard.finished(&install, Ended::Finished(Ok(vec![])));
    let [register] = next.as_slice() else {
        panic!("one registration: {next:?}");
    };
    assert!(matches!(register, Job::Register { hub: Target::Remote(hub), .. } if hub.name == "studio"));
    assert_eq!(cells(&dashboard, row)[Column::Daemon.index()], Cell::Busy("登録中"));

    let next = dashboard.finished(register, Ended::Finished(Ok(vec![])));
    let [reread] = next.as_slice() else {
        panic!("a read of the row: {next:?}");
    };
    assert!(matches!(reread, Job::Read { row: r, .. } if *r == row));
    let status = Status {
        daemon: Some("1.110.2".into()),
        ..bare(linux(false))
    };
    assert!(dashboard.finished(reread, Ended::Read(Ok(status))).is_empty());

    let cells = cells(&dashboard, row);
    assert_eq!(cells[Column::Daemon.index()], installed("1.110.2"));
    // Claude Code can go on it now.
    assert_eq!(cells[Column::Claude.index()], Cell::Install);
    let rows = dashboard.rows();
    let lines = &rows[5].lines;
    assert!(lines.iter().any(|line| line.tone == Tone::Success), "{lines:?}");
}

#[test]
fn with_gasho_hub_on_this_computer_what_goes_in_registers_with_it() {
    // A first run that put gasho-hub on this computer keeps no machine as gasho-hub's.
    let mut dashboard = Dashboard::new(mac(), None);
    let mini = dashboard.add(destination("mini"));
    read(
        &mut dashboard,
        RowId::Here,
        Status {
            hub: Some("1.110.3".into()),
            daemon: Some("1.110.2".into()),
            ..bare(mac())
        },
    );
    read(&mut dashboard, mini, bare(mac()));

    assert_eq!(dashboard.hub(), Some(Target::Here));
    assert_eq!(
        cells(&dashboard, RowId::Here)[Column::Hub.index()],
        installed("1.110.3")
    );

    assert_eq!(
        dashboard.press(RowId::Here, Column::Desktop),
        Some(Job::Install {
            row: RowId::Here,
            column: Column::Desktop,
            destination: None,
            hub: Some(Target::Here),
        })
    );
    let senju = dashboard.press(mini, Column::Senju).expect("「インストール」 of Senju");
    assert!(
        matches!(
            &senju,
            Job::Install {
                column: Column::Senju,
                hub: Some(Target::Here),
                ..
            }
        ),
        "{senju:?}"
    );

    let daemon = dashboard
        .press(mini, Column::Daemon)
        .expect("「インストール」 of Daemon");
    let next = dashboard.finished(&daemon, Ended::Finished(Ok(vec![])));
    assert!(
        matches!(next.as_slice(), [Job::Register { row, hub: Target::Here, .. }] if *row == mini),
        "{next:?}"
    );
}

#[test]
fn a_destination_ssh_has_not_connected_to_says_to_connect_with_ssh_first() {
    let said = dashboard::add_error(&AddError::Unknown("dev@build-03".into()));
    assert!(said.contains("足せません"), "{said}");
    assert!(said.contains("ssh dev@build-03"), "{said}");
}

#[test]
fn a_machine_that_cannot_be_read_or_whose_work_failed_says_so_on_its_row() {
    let mut dashboard = after_the_first_run();

    // gpu-box cannot be read again; studio is read.
    let gpu_box = dashboard.read(RowId::Machine(1)).unwrap();
    let studio = dashboard.read(RowId::Machine(0)).unwrap();
    let refused = "ssh: connect to host gpu-box.lan port 22: Connection refused";
    dashboard.finished(&gpu_box, Ended::Read(Err(refused.into())));
    dashboard.finished(
        &studio,
        Ended::Read(Ok(Status {
            hub: Some("1.110.3".into()),
            daemon: Some("1.110.2".into()),
            claude: claude(true),
            ..bare(linux(false))
        })),
    );

    let rows = dashboard.rows();
    assert!(
        rows[2]
            .lines
            .iter()
            .any(|line| line.tone == Tone::Error && line.text.contains("Connection refused")),
        "{:?}",
        rows[2].lines
    );
    assert!(rows[1].lines.iter().all(|line| line.tone != Tone::Error));
    assert_eq!(rows[1].cells[Column::Hub.index()], installed("1.110.3"));

    // gasho-daemon fails to go on nas; this computer's goes in.
    let nas = dashboard.press(RowId::Machine(2), Column::Daemon).unwrap();
    let here = dashboard.press(RowId::Here, Column::Daemon).unwrap();
    let why = "curl: (22) The requested URL returned error: 404";
    assert!(dashboard.finished(&nas, Ended::Finished(Err(why.into()))).is_empty());
    assert!(!dashboard.finished(&here, Ended::Finished(Ok(vec![]))).is_empty());

    let rows = dashboard.rows();
    assert!(
        rows[3]
            .lines
            .iter()
            .any(|line| line.tone == Tone::Error && line.text.contains("404"))
    );
    // Its 「インストール」 is there to try again.
    assert_eq!(rows[3].cells[Column::Daemon.index()], Cell::Install);
    assert!(rows[0].lines.iter().all(|line| line.tone != Tone::Error));
}

/// What 「更新を調べる」 read: `version` for each program, and no newer installer.
fn latest(version: &str) -> Latest {
    Latest {
        programs: Program::ALL.map(|_| Ok(version.to_owned())),
        installer: Ok(None),
    }
}

/// Presses 「更新を調べる」, and has it read `latest`.
fn checked(dashboard: &mut Dashboard, latest: Latest) {
    let job = dashboard.check().expect("「更新を調べる」");
    assert!(matches!(job, Job::Check), "{job:?}");
    assert!(dashboard.checking());
    assert!(dashboard.finished(&job, Ended::Checked(latest)).is_empty());
    assert!(!dashboard.checking());
}

fn old(version: &str) -> Cell {
    Cell::Old(version.into())
}

/// Ends `reads` (and the reads their ends start) with what `status` says of each row.
fn finish_reads(dashboard: &mut Dashboard, mut reads: Vec<Job>, status: impl Fn(RowId) -> Status) {
    while let Some(job) = reads.pop() {
        let Job::Read { row, .. } = &job else {
            panic!("a read: {job:?}");
        };
        let row = *row;
        reads.extend(dashboard.finished(&job, Ended::Read(Ok(status(row)))));
    }
}

#[test]
fn a_check_marks_the_old_cells_with_the_new_version_and_offers_to_update_them() {
    let mut dashboard = after_the_first_run();
    // Before 「更新を調べる」, nothing is said of new versions.
    assert_eq!(dashboard.band(), None);
    checked(&mut dashboard, latest("1.111.0"));

    assert_eq!(
        cells(&dashboard, RowId::Here),
        [
            Cell::Unavailable,
            Cell::Install,
            old("1.111.0"),
            old("1.111.0"),
            Cell::Unavailable
        ]
    );
    assert_eq!(
        cells(&dashboard, RowId::Machine(0)),
        [
            old("1.111.0"),
            old("1.111.0"),
            Cell::Unavailable,
            Cell::Unavailable,
            installed("ログイン済み")
        ]
    );
    assert_eq!(
        cells(&dashboard, RowId::Machine(1))[Column::Daemon.index()],
        old("1.111.0")
    );
    assert_eq!(
        dashboard.band(),
        Some(Band::Available {
            text: "1.111.0 が出ています".into(),
            count: 5,
            reopens: true,
        })
    );

    // Versions that are not all one are not named.
    let mut mixed = latest("1.111.0");
    mixed.programs[Program::Daemon as usize] = Ok("1.111.2".into());
    checked(&mut dashboard, mixed);
    assert_eq!(
        cells(&dashboard, RowId::Machine(1))[Column::Daemon.index()],
        old("1.111.2")
    );
    assert!(
        matches!(dashboard.band(), Some(Band::Available { text, count: 5, .. }) if text == "新しい版が出ています"),
        "{:?}",
        dashboard.band()
    );
}

/// 4rtofl/Gasho.Epic#1020: the Hub cell goes by gasho-hub's version alone, and nothing updates a gasho-web.
#[test]
fn a_hub_is_old_by_gasho_hub_alone_and_its_update_is_gasho_hubs_alone() {
    assert!(Program::ALL.iter().all(|program| program.command() != "gasho-web"));

    let mut dashboard = after_the_first_run();
    let mut hub_only = latest("1.110.0");
    hub_only.programs[Program::Hub as usize] = Ok("1.111.1".into());
    checked(&mut dashboard, hub_only);
    assert_eq!(
        cells(&dashboard, RowId::Machine(0))[Column::Hub.index()],
        old("1.111.1")
    );

    let update = dashboard.update_all().expect("「1 つを更新する」");
    assert!(
        matches!(&update, Job::Update { column: Column::Hub, to, .. } if to == &[(Program::Hub, "1.111.1".to_owned())]),
        "{update:?}"
    );
}

#[test]
fn the_updates_go_one_at_a_time_and_the_table_says_the_new_versions() {
    let mut dashboard = after_the_first_run();
    checked(&mut dashboard, latest("1.111.0"));

    let mut job = dashboard.update_all().expect("「5 つを更新する」");
    assert!(
        matches!(&job, Job::Update { row: RowId::Machine(0), column: Column::Hub, to, .. }
            if to == &[(Program::Hub, "1.111.0".to_owned())]),
        "{job:?}"
    );
    assert_eq!(
        cells(&dashboard, RowId::Machine(0))[Column::Hub.index()],
        Cell::Busy("更新中")
    );
    assert_eq!(
        dashboard.band(),
        Some(Band::Updating {
            text: "1.111.0 に更新しています".into(),
            done: 0,
            total: 5,
        })
    );
    // Neither a second 「更新する」 nor 「更新を調べる」 while they go on.
    assert!(dashboard.update_all().is_none());
    assert!(dashboard.check().is_none());

    // gasho-hub first, Gasho.GPUI last. Each row is read again after its update.
    let mut order = Vec::new();
    let mut reads = Vec::new();
    for done in 1..=5 {
        let Job::Update { row, column, .. } = &job else {
            panic!("an update: {job:?}");
        };
        order.push((*row, *column));
        let next = dashboard.finished(&job, Ended::Finished(Ok(vec![])));
        reads.extend(next.iter().filter(|j| matches!(j, Job::Read { .. })).cloned());
        let updates: Vec<&Job> = next.iter().filter(|j| matches!(j, Job::Update { .. })).collect();
        if done < 5 {
            assert!(
                matches!(dashboard.band(), Some(Band::Updating { done: d, total: 5, .. }) if d == done),
                "{:?}",
                dashboard.band()
            );
            let [update] = updates.as_slice() else {
                panic!("the next update: {next:?}");
            };
            job = (*update).clone();
        } else {
            assert!(updates.is_empty(), "{next:?}");
        }
    }
    assert_eq!(
        order,
        [
            (RowId::Machine(0), Column::Hub),
            (RowId::Machine(0), Column::Daemon),
            (RowId::Machine(1), Column::Daemon),
            (RowId::Here, Column::Senju),
            (RowId::Here, Column::Desktop),
        ]
    );
    assert_eq!(
        dashboard.band(),
        Some(Band::Done {
            text: "1.111.0 に更新しました".into(),
            failed: false,
        })
    );

    // The rows read again say the new versions. A row whose update ended while it was being read is read once more.
    let after = |row: RowId| match row {
        RowId::Here => Status {
            gpui: Some("1.111.0".into()),
            senju: Some("1.111.0".into()),
            ..bare(mac())
        },
        RowId::Machine(0) => Status {
            hub: Some("1.111.0".into()),
            daemon: Some("1.111.0".into()),
            claude: claude(true),
            ..bare(linux(false))
        },
        _ => Status {
            daemon: Some("1.111.0".into()),
            claude: claude(false),
            ..bare(linux(false))
        },
    };
    finish_reads(&mut dashboard, reads, after);
    assert_eq!(
        cells(&dashboard, RowId::Here)[Column::Desktop.index()],
        installed("1.111.0")
    );
    assert_eq!(
        cells(&dashboard, RowId::Here)[Column::Senju.index()],
        installed("1.111.0")
    );
    assert_eq!(
        cells(&dashboard, RowId::Machine(0))[Column::Hub.index()],
        installed("1.111.0")
    );
    assert_eq!(
        cells(&dashboard, RowId::Machine(0))[Column::Daemon.index()],
        installed("1.111.0")
    );
    assert_eq!(
        cells(&dashboard, RowId::Machine(1))[Column::Daemon.index()],
        installed("1.111.0")
    );

    dashboard.close_band();
    assert_eq!(dashboard.band(), None);
}

#[test]
fn with_no_new_version_it_says_all_are_the_latest() {
    let mut dashboard = after_the_first_run();
    // What is in, and a gasho-hub newer than the latest release.
    let mut same = latest("1.110.2");
    same.programs[Program::Hub as usize] = Ok("1.110.0".into());
    same.programs[Program::Gpui as usize] = Ok("1.110.0".into());
    same.programs[Program::Senju as usize] = Ok("1.110.1".into());
    checked(&mut dashboard, same);

    assert_eq!(
        dashboard.band(),
        Some(Band::Done {
            text: "すべて最新の版です".into(),
            failed: false,
        })
    );
    assert!(dashboard.update_all().is_none());
    assert_eq!(
        cells(&dashboard, RowId::Machine(0))[Column::Hub.index()],
        installed("1.110.3")
    );
    assert_eq!(
        cells(&dashboard, RowId::Here)[Column::Desktop.index()],
        installed("1.110.0")
    );
}

#[test]
fn an_update_that_fails_says_so_on_its_cell_and_the_others_go_on() {
    let mut dashboard = after_the_first_run();
    checked(&mut dashboard, latest("1.111.0"));

    let first = dashboard.update_all().unwrap();
    let why = "gasho-hub: could not download 1.111.0";
    let next = dashboard.finished(&first, Ended::Finished(Err(why.into())));
    assert_eq!(
        cells(&dashboard, RowId::Machine(0))[Column::Hub.index()],
        Cell::Failed("更新できません")
    );
    let rows = dashboard.rows();
    assert!(
        rows[1]
            .lines
            .iter()
            .any(|line| line.tone == Tone::Error && line.text.contains(why)),
        "{:?}",
        rows[1].lines
    );

    let mut reads: Vec<Job> = next.iter().filter(|j| matches!(j, Job::Read { .. })).cloned().collect();
    let mut job = next
        .into_iter()
        .find(|j| matches!(j, Job::Update { .. }))
        .expect("the next update goes on");
    loop {
        let next = dashboard.finished(&job, Ended::Finished(Ok(vec![])));
        reads.extend(next.iter().filter(|j| matches!(j, Job::Read { .. })).cloned());
        match next.into_iter().find(|j| matches!(j, Job::Update { .. })) {
            Some(update) => job = update,
            None => break,
        }
    }
    assert_eq!(
        dashboard.band(),
        Some(Band::Done {
            text: "4 つを更新し、1 つは更新できませんでした".into(),
            failed: true,
        })
    );
    // studio read again still has the old gasho-hub: its cell still says the update failed.
    finish_reads(&mut dashboard, reads, |row| match row {
        RowId::Machine(0) => Status {
            hub: Some("1.110.3".into()),
            daemon: Some("1.111.0".into()),
            claude: claude(true),
            ..bare(linux(false))
        },
        RowId::Here => Status {
            gpui: Some("1.111.0".into()),
            senju: Some("1.111.0".into()),
            ..bare(mac())
        },
        _ => Status {
            daemon: Some("1.111.0".into()),
            claude: claude(false),
            ..bare(linux(false))
        },
    });
    assert_eq!(
        cells(&dashboard, RowId::Machine(0))[Column::Hub.index()],
        Cell::Failed("更新できません")
    );
    assert_eq!(
        cells(&dashboard, RowId::Machine(0))[Column::Daemon.index()],
        installed("1.111.0")
    );
}

#[test]
fn a_latest_version_that_cannot_be_read_is_a_failure_on_its_cells() {
    let mut dashboard = after_the_first_run();
    let mut some = latest("1.111.0");
    let why = "https://gasho.4rtofl.org/gpui/latest.json が 522 を返しました";
    some.programs[Program::Gpui as usize] = Err(why.into());
    checked(&mut dashboard, some);

    assert_eq!(
        cells(&dashboard, RowId::Here)[Column::Desktop.index()],
        Cell::Failed("調べられません")
    );
    let rows = dashboard.rows();
    assert!(
        rows[0]
            .lines
            .iter()
            .any(|line| line.tone == Tone::Error && line.text.contains("522")),
        "{:?}",
        rows[0].lines
    );
    // The others are offered all the same, and Gasho.GPUI is not among them.
    assert_eq!(
        dashboard.band(),
        Some(Band::Available {
            text: "1.111.0 が出ています".into(),
            count: 4,
            reopens: false,
        })
    );
}

/// What 「更新を調べる」 read: 1.111.0 of every program, and of the installer, which goes in by `way`.
fn with_installer(way: Way) -> Latest {
    let mut read = latest("1.111.0");
    read.installer = Ok(Some(NewInstaller {
        version: "1.111.0".into(),
        way,
    }));
    read
}

#[test]
fn a_new_release_of_the_installer_is_told() {
    let mut dashboard = after_the_first_run();
    assert_eq!(dashboard.installer_update(), None);
    // Where it cannot replace itself, it is told with 「開く」, and nothing is there to press for an update.
    for way in [Way::Page, Way::Move] {
        checked(&mut dashboard, with_installer(way));
        let told = dashboard.installer_update().expect("the new release");
        assert_eq!((told.version.as_str(), told.way), ("1.111.0", way));
        assert_eq!(dashboard.update_installer(), None);
        assert!(!dashboard.replacing());
    }
}

#[test]
fn the_installer_updates_itself_once_pressed_and_can_be_pressed_again_after_a_failure() {
    let mut dashboard = after_the_first_run();
    checked(&mut dashboard, with_installer(Way::Replace));
    assert!(!dashboard.replacing());

    let job = dashboard.update_installer().expect("「更新する」");
    let update = Job::UpdateInstaller {
        version: "1.111.0".into(),
    };
    assert_eq!(job, update);
    assert!(dashboard.replacing());
    // The installer ends once its update is ready: no other work starts, which would stop with it.
    assert_eq!(dashboard.update_installer(), None);
    assert_eq!(dashboard.check(), None);
    assert_eq!(dashboard.update_all(), None);
    let (row, column) = TO_INSTALL;
    assert_eq!(dashboard.press(row, column), None);

    let failed = Ended::Finished(Err("SHA-256 が manifest と違います".into()));
    assert!(dashboard.finished(&job, failed).is_empty());
    assert!(!dashboard.replacing() && !dashboard.replaced());
    let why = dashboard.installer_failure().expect("why it failed");
    assert!(why.contains("SHA-256"), "{why}");

    assert_eq!(dashboard.update_installer(), Some(update));
    assert_eq!(dashboard.installer_failure(), None);
    dashboard.finished(&job, Ended::Finished(Ok(vec![])));
    assert!(dashboard.replaced());
}

#[test]
fn the_installer_does_not_update_itself_while_it_works_on_a_machine() {
    let mut dashboard = after_the_first_run();
    checked(&mut dashboard, with_installer(Way::Replace));
    let (row, column) = TO_INSTALL;
    let install = dashboard.press(row, column).expect("「インストール」");
    assert!(dashboard.working());
    assert_eq!(dashboard.update_installer(), None);

    dashboard.finished(&install, Ended::Finished(Err("404".into())));
    assert!(!dashboard.working());
    assert!(dashboard.update_installer().is_some());
}

/// Reads the latest releases and replaces Gasho.GPUI from an HTTP server of the test's own, in place of
/// gasho.4rtofl.org and GitHub's API.
mod over_http {
    use std::fmt::Write as _;
    use std::fs;
    use std::io::Write as _;

    use gasho_installer::release;
    use gasho_installer::update::{self, NewInstaller, Program, Way};
    use sha2::{Digest, Sha256};

    use super::common::{self, tar_gz};

    fn manifest(version: &str) -> Vec<u8> {
        format!(r#"{{"version": "{version}", "platforms": {{}}}}"#).into_bytes()
    }

    #[test]
    fn the_latest_versions_are_read_and_one_that_cannot_be_read_fails_alone() {
        let releases = r#"[
            {"tag_name": "installer-v1.112.0", "draft": true, "prerelease": false},
            {"tag_name": "installer-v1.111.0", "draft": false, "prerelease": true},
            {"tag_name": "installer-v1.110.0", "draft": false, "prerelease": false},
            {"tag_name": "installer-vnext", "draft": false, "prerelease": false}
        ]"#;
        let base = common::http(vec![
            ("/hub/latest.json", 200, manifest("1.111.0")),
            ("/daemon/latest.json", 200, manifest("1.110.0")),
            ("/gpui/latest.json", 522, b"error code: 522".to_vec()),
            ("/senju/latest.json", 200, manifest("1.111")),
            ("/releases", 200, releases.as_bytes().to_vec()),
        ]);
        let installer = format!("{base}/releases?per_page=100");

        let latest = update::check(&base, &installer, "1.110.0");
        let of = |program: Program| latest.programs[program as usize].clone();
        assert_eq!(of(Program::Hub), Ok("1.111.0".into()));
        assert_eq!(of(Program::Daemon), Ok("1.110.0".into()));
        let why = of(Program::Gpui).unwrap_err();
        assert!(why.contains("522"), "{why}");
        // A version not x.y.z is not taken as one.
        assert!(of(Program::Senju).is_err());
        // A draft is not out yet; a pre-release is, on Beta. This test's program is not one a release's archive unpacks.
        let new = NewInstaller {
            version: "1.111.0".into(),
            way: Way::Page,
        };
        assert_eq!(latest.installer, Ok(Some(new)));

        assert_eq!(update::check(&base, &installer, "1.111.0").installer, Ok(None));
    }

    #[test]
    fn gasho_gpui_is_not_replaced_while_it_replaces_itself() {
        let Some(platform) = release::this_platform() else {
            return;
        };
        let program = if cfg!(windows) { "gasho-gpui.exe" } else { "gasho-gpui" };
        let archive = tar_gz(program, b"new");
        let sha256 = Sha256::digest(&archive).iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
        let file = "gasho-gpui-test.tar.gz";
        let manifest = serde_json::json!({
            "version": "1.111.0",
            "platforms": { platform: { "file": file, "sha256": sha256, "size": archive.len() } },
        });
        let base = common::http(vec![
            ("/latest.json", 200, manifest.to_string().into_bytes()),
            ("/1.111.0/gasho-gpui-test.tar.gz", 200, archive),
        ]);
        let dir = common::folder("gpui-lock").join("gpui");
        fs::create_dir_all(&dir).unwrap();
        fs::File::create(dir.join(program)).unwrap().write_all(b"old").unwrap();

        // Gasho.GPUI holds the lock while it replaces itself (4rtofl/Gasho.Epic#998).
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(release::gpui_lock(&dir))
            .unwrap();
        lock.lock().unwrap();
        let why = release::update_gpui(&base, &dir, false).unwrap_err();
        assert!(why.contains("自分で更新"), "{why}");
        assert_eq!(fs::read(dir.join(program)).unwrap(), b"old");

        drop(lock);
        assert_eq!(release::update_gpui(&base, &dir, false), Ok(vec![]));
        assert_eq!(fs::read(dir.join(program)).unwrap(), b"new");
        let said = fs::read_to_string(dir.join(release::GPUI_VERSION)).unwrap();
        assert_eq!(said.trim(), "1.111.0");
    }
}

/// Reads machines over an ssh of the test's own, which runs the script with the machine's home in `<dir>/<destination>`
/// ("bad" refuses the connection): what is on a machine is read where Gasho's install.sh puts it.
#[cfg(unix)]
mod over_ssh {
    use std::fs;
    use std::path::Path;

    use gasho_installer::ssh::Ssh;
    use gasho_installer::status;

    use super::{Cell, Column, Dashboard, cells, common, destination, installed, mac, read};

    fn ssh(dir: &Path) -> Ssh {
        let program = dir.join("ssh");
        common::program(
            &program,
            &format!(
                r#"#!/bin/sh
while [ "$1" != "--" ]; do shift; done
dest=$2
if [ "$dest" = bad ]; then
  cat >/dev/null
  echo "ssh: connect to host bad port 22: Connection refused" >&2
  exit 255
fi
HOME='{dir}'/"$dest" GASHO_SENJU_APPLICATIONS='{dir}'/"$dest"/Applications PATH=/usr/bin:/bin exec sh -s
"#,
                dir = dir.display()
            ),
        );
        Ssh {
            program,
            ..Ssh::default()
        }
    }

    /// A program at `path` that says `version` when asked.
    fn says(path: &Path, version: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        common::program(path, &format!("#!/bin/sh\necho '{version}'\n"));
    }

    #[test]
    fn the_versions_are_read_where_install_sh_puts_the_programs() {
        let dir = common::folder("status-read");
        let ssh = ssh(&dir);
        let studio = dir.join("studio");
        let bin = studio.join(".local/bin");
        says(&bin.join("gasho-hub"), "1.110.3");
        says(&bin.join("gasho-daemon"), "1.110.2");
        says(&bin.join("claude"), "2.1.11 (Claude Code)");
        // Senju's install.sh puts it in ~/.local/bin on Linux, and its app in /Applications on macOS.
        says(&bin.join("gasho-senju"), "gasho-senju 1.110.1");
        says(
            &studio.join("Applications/Gasho Senju.app/Contents/MacOS/gasho-senju"),
            "gasho-senju 1.110.1",
        );
        fs::write(studio.join(".claude.json"), r#"{"oauthAccount": {}}"#).unwrap();
        fs::create_dir_all(dir.join("empty")).unwrap();

        let status = status::read(&ssh, "studio").unwrap();
        assert_eq!(status.hub.as_deref(), Some("1.110.3"));
        assert_eq!(status.daemon.as_deref(), Some("1.110.2"));
        assert_eq!(status.senju.as_deref(), Some("1.110.1"));
        let claude = status.claude.unwrap();
        assert_eq!(claude.version, "2.1.11");
        assert_eq!(Path::new(&claude.path), bin.join("claude"));
        assert!(claude.logged_in);

        let empty = status::read(&ssh, "empty").unwrap();
        assert_eq!(
            (empty.hub, empty.daemon, empty.senju, empty.claude),
            (None, None, None, None)
        );
    }

    /// The Hub cell of `machine`, read over `ssh`.
    fn hub_cell(ssh: &Ssh, machine: &str) -> Cell {
        let mut dashboard = Dashboard::new(mac(), None);
        let row = dashboard.add(destination(machine));
        read(&mut dashboard, row, status::read(ssh, machine).unwrap());
        cells(&dashboard, row)[Column::Hub.index()].clone()
    }

    #[test]
    fn gasho_hub_is_in_without_gasho_web() {
        let dir = common::folder("status-hub-alone");
        let ssh = ssh(&dir);
        says(&dir.join("studio/.local/bin/gasho-hub"), "1.110.3");
        assert_eq!(hub_cell(&ssh, "studio"), installed("1.110.3"));
    }

    #[test]
    fn a_gasho_web_left_on_a_machine_is_not_run_nor_shown() {
        let dir = common::folder("status-web-left");
        let ssh = ssh(&dir);
        // It leaves a mark when it runs.
        let web = |machine: &str| {
            let path = dir.join(machine).join(".local/bin/gasho-web");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let ran = dir.join(format!("{machine}.ran"));
            common::program(&path, &format!("#!/bin/sh\n: > '{}'\necho 1.90.0\n", ran.display()));
            ran
        };
        says(&dir.join("studio/.local/bin/gasho-hub"), "1.110.3");
        let ran = [web("studio"), web("attic")];

        assert_eq!(hub_cell(&ssh, "studio"), installed("1.110.3"));
        // gasho-web alone is not a Hub.
        assert_eq!(hub_cell(&ssh, "attic"), Cell::Unavailable);
        for ran in ran {
            assert!(!ran.exists(), "{}", ran.display());
        }
    }

    #[test]
    fn claude_code_with_no_one_logged_in_is_read_as_such() {
        let dir = common::folder("status-login");
        let ssh = ssh(&dir);
        says(&dir.join("gpu-box/.local/bin/claude"), "2.1.11 (Claude Code)");
        let claude = status::read(&ssh, "gpu-box").unwrap().claude.unwrap();
        assert!(!claude.logged_in);
    }

    #[test]
    fn a_machine_ssh_cannot_reach_is_a_failure_of_its_own() {
        let dir = common::folder("status-bad");
        let ssh = ssh(&dir);
        fs::create_dir_all(dir.join("good")).unwrap();
        let (bad, good) = std::thread::scope(|s| {
            let bad = s.spawn(|| status::read(&ssh, "bad"));
            let good = s.spawn(|| status::read(&ssh, "good"));
            (bad.join().unwrap(), good.join().unwrap())
        });
        let why = bad.unwrap_err();
        assert!(why.contains("Connection refused"), "{why}");
        assert!(good.is_ok(), "{good:?}");
    }
}
