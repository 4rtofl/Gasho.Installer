// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! 4rtofl/Gasho.Installer#64's 完了の条件 1 and 2: the first open shows how Gasho Canary goes in, and one on a computer
//! where 「完了」 of the steps was pressed, in an installer before this one, shows the dashboard with the machines it
//! kept. Also what the installer writes for Gasho.GPUI, which keeps the
//! settings gpui.json had.

mod common;

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use gasho_installer::flow::Screen;
use gasho_installer::state::{self, Registration};

#[test]
fn the_first_open_shows_the_guide_and_one_after_done_the_dashboard() {
    let path = common::folder("first-run").join("gasho").join("installer.json");
    assert_eq!(Screen::first(&state::load(&path).unwrap()), Screen::Guide);

    state::finish(&path, vec!["studio".into(), "gpu-box".into()], Some("studio".into())).unwrap();

    let saved = state::load(&path).unwrap();
    assert!(saved.first_run_done);
    assert_eq!(Screen::first(&saved), Screen::Dashboard);
    assert_eq!(saved.machines, ["studio", "gpu-box"]);
    assert_eq!(saved.hub.as_deref(), Some("studio"));
}

#[test]
fn a_file_of_the_installer_before_the_dashboard_opens_the_dashboard() {
    let path = common::folder("first-run-before").join("installer.json");
    fs::write(&path, r#"{"firstRunDone": true}"#).unwrap();

    let saved = state::load(&path).unwrap();
    assert_eq!(Screen::first(&saved), Screen::Dashboard);
    assert!(saved.machines.is_empty());
    assert_eq!(saved.hub, None);
}

#[test]
fn keeping_the_machines_keeps_what_a_later_installer_wrote() {
    let path = common::folder("first-run-keeps").join("installer.json");
    fs::write(&path, r#"{"firstRunDone": true, "machines": ["studio"], "later": 1}"#).unwrap();

    state::keep(&path, vec!["studio".into(), "build-01".into()], Some("studio".into())).unwrap();

    let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(json["firstRunDone"], true);
    assert_eq!(json["machines"][1], "build-01");
    assert_eq!(json["hub"], "studio");
    assert_eq!(json["later"], 1);
}

fn vars(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let pairs: Vec<(String, String)> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    move |name: &str| pairs.iter().find(|(k, _)| k == name).map(|(_, v)| OsString::from(v))
}

#[test]
fn gpui_json_is_where_gasho_gpui_reads_it() {
    // Gasho.GPUI's config::resolve_path.
    let mac = state::resolve_gpui_path("macos", vars(&[("HOME", "/Users/a")]));
    assert_eq!(
        mac,
        Some(PathBuf::from("/Users/a/Library/Application Support/gasho/gpui.json"))
    );
    let linux = state::resolve_gpui_path("linux", vars(&[("HOME", "/home/a")]));
    assert_eq!(linux, Some(PathBuf::from("/home/a/.config/gasho/gpui.json")));
    let xdg = state::resolve_gpui_path("linux", vars(&[("HOME", "/home/a"), ("XDG_CONFIG_HOME", "/x")]));
    assert_eq!(xdg, Some(PathBuf::from("/x/gasho/gpui.json")));
    let windows = state::resolve_gpui_path("windows", vars(&[("APPDATA", r"C:\Users\a\AppData\Roaming")]));
    assert_eq!(
        windows,
        Some(
            PathBuf::from(r"C:\Users\a\AppData\Roaming")
                .join("gasho")
                .join("gpui.json")
        )
    );
    let set = state::resolve_gpui_path(
        "linux",
        vars(&[("HOME", "/home/a"), ("GASHO_GPUI_CONFIG", "/t/g.json")]),
    );
    assert_eq!(set, Some(PathBuf::from("/t/g.json")));
    // installer.json is beside it.
    let installer = state::resolve_path("linux", vars(&[("HOME", "/home/a")]));
    assert_eq!(installer, Some(PathBuf::from("/home/a/.config/gasho/installer.json")));
}

#[test]
fn the_registration_goes_into_gpui_json_with_its_other_settings_kept() {
    let path = common::folder("gpui-json").join("gasho").join("gpui.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        r#"{"server":"http://old:7742","deviceId":"d0","token":"t0","name":"old","chatTextSize":16}"#,
    )
    .unwrap();
    let registration = Registration {
        server: "http://studio.lan:7742".into(),
        device_id: "d1".into(),
        token: "t1".into(),
        name: "mac".into(),
    };

    state::write_gpui(&path, &registration).unwrap();

    let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(json["server"], "http://studio.lan:7742");
    assert_eq!(json["deviceId"], "d1");
    assert_eq!(json["token"], "t1");
    assert_eq!(json["name"], "mac");
    assert_eq!(json["chatTextSize"], 16);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // The token lets anyone holding it act as this device.
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    }
}
