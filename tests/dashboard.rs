// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! 完了の条件 of the dashboard: each machine's programs and their versions in the table (1), a gasho-daemon put on a
//! machine added and registered with gasho-hub (2, as far as the work it starts), 「—」 where a program does not go
//! (3), a destination ssh has not connected to (4), and a machine that cannot be read or whose work failed, on its own
//! row (5).

mod common;

use gasho_installer::dashboard::{self, Cell, Column, Dashboard, Ended, Job};
use gasho_installer::flow::{RowId, Tone};
use gasho_installer::hosts::{AddError, Destination};
use gasho_installer::status::{Claude, Status};
use gasho_installer::system::{Os, System};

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
    assert_eq!(dashboard.hub().map(|hub| hub.name.as_str()), Some("studio"));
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
    assert!(matches!(register, Job::Register { hub, .. } if hub.name == "studio"));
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

/// Reads machines over an ssh of the test's own, which runs the script with the machine's home in `<dir>/<destination>`
/// ("bad" refuses the connection): what is on a machine is read where Gasho's install.sh puts it.
#[cfg(unix)]
mod over_ssh {
    use std::fs;
    use std::path::Path;

    use gasho_installer::ssh::Ssh;
    use gasho_installer::status;

    use super::common;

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
