// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! Gasho.GPUI put in and updated as an app on a Mac, and as before elsewhere (4rtofl/Gasho.Epic#1441), from an HTTP
//! server of the test's own. The folders are the test's, given to [`Gpui`]: a Mac's way is tried on Linux too, and
//! neither the computer's /Applications nor its home is touched.

mod common;

use std::fmt::Write as _;
use std::fs;

use gasho_installer::release::{self, Gpui};
use sha2::{Digest, Sha256};

const PROGRAM: &str = if cfg!(windows) { "gasho-gpui.exe" } else { "gasho-gpui" };

/// An archive of a release, as its manifest and the server have it.
struct Served {
    platform: &'static str,
    file: &'static str,
    bytes: Vec<u8>,
    size: usize,
    sha256: String,
    status: u16,
}

impl Served {
    fn new(platform: &'static str, file: &'static str, bytes: Vec<u8>) -> Self {
        let sha256 = Sha256::digest(&bytes).iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
        Self {
            platform,
            file,
            size: bytes.len(),
            sha256,
            bytes,
            status: 200,
        }
    }

    /// The program alone, whose bytes are `text`.
    fn bare(platform: &'static str, text: &str) -> Self {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        let mut builder = tar::Builder::new(gz);
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder.append_data(&mut header, PROGRAM, text.as_bytes()).unwrap();
        let bytes = builder.into_inner().unwrap().finish().unwrap();
        Self::new(platform, "gasho-gpui-bare.tar.gz", bytes)
    }
}

/// Serves the release `version` with `archives`. Returns where the releases are.
fn serve(version: &str, archives: Vec<Served>) -> String {
    let platforms: serde_json::Map<String, serde_json::Value> = archives
        .iter()
        .map(|a| {
            let archive = serde_json::json!({ "file": a.file, "sha256": a.sha256, "size": a.size });
            (a.platform.to_owned(), archive)
        })
        .collect();
    let manifest = serde_json::json!({ "version": version, "platforms": platforms }).to_string();
    let paths: Vec<String> = archives.iter().map(|a| format!("/{version}/{}", a.file)).collect();
    let mut routes = vec![("/latest.json", 200, manifest.into_bytes())];
    for (path, archive) in paths.iter().zip(archives) {
        routes.push((path.as_str(), archive.status, archive.bytes));
    }
    common::http(routes)
}

/// 8: Windows and Linux have the program in its folder, whatever a Mac's app is in the release.
#[test]
fn a_computer_that_is_not_a_mac_has_the_program_in_its_folder() {
    let Some(platform) = release::this_platform() else {
        return;
    };
    let here = Gpui::here().unwrap();
    assert_eq!(here.applications.is_empty(), !cfg!(target_os = "macos"));

    let root = common::folder("gpui-app-elsewhere");
    let gpui = Gpui {
        platform,
        dir: root.join("gasho/gpui"),
        applications: Vec::new(),
        bin: None,
    };
    let app = || Served::new("darwin-arm64-app", "gasho-gpui-darwin-arm64.zip", b"an app".to_vec());

    let program = gpui
        .install(&serve("1.121.0", vec![Served::bare(platform, "one"), app()]))
        .unwrap();
    assert_eq!(program, gpui.dir.join(PROGRAM));
    assert_eq!(fs::read_to_string(&program).unwrap(), "one");
    assert_eq!(gpui.version().as_deref(), Some("1.121.0"));

    let releases = serve("1.122.0", vec![Served::bare(platform, "two"), app()]);
    assert_eq!(gpui.update(&releases, false), Ok(vec![]));
    assert_eq!(gpui.program(), Some(program.clone()));
    assert_eq!(fs::read_to_string(&program).unwrap(), "two");
    assert_eq!(gpui.version().as_deref(), Some("1.122.0"));
}

/// A Mac's way: Unix's permissions and symbolic links.
#[cfg(unix)]
mod on_a_mac {
    use std::io::{Cursor, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use gasho_installer::release::{GPUI_APP, GPUI_APP_ID, GPUI_VERSION};
    use gasho_installer::update;
    use zip::write::SimpleFileOptions;

    use super::*;

    const MAC: &str = "darwin-arm64";

    /// A Mac in the folder `root`.
    fn mac(root: &Path) -> Gpui {
        fs::create_dir_all(root.join("Applications")).unwrap();
        Gpui {
            platform: MAC,
            dir: root.join("home/.local/share/gasho/gpui"),
            applications: vec![root.join("Applications"), root.join("home/Applications")],
            bin: Some(root.join("home/.local/bin")),
        }
    }

    /// The names in `folder`, hidden ones too: none when it is not there.
    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn info(identifier: &str, version: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>{identifier}</string>
  <key>CFBundleExecutable</key>
  <string>gasho-gpui</string>
  <key>CFBundleShortVersionString</key>
  <string>{version}</string>
</dict>
</plist>
"#
        )
    }

    /// The release's zip of the app, whose program's bytes are `program` (`None`: it has none).
    fn app(version: &str, program: Option<&str>) -> Served {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let file = |mode| SimpleFileOptions::default().unix_permissions(mode);
        let name = |path: &str| format!("{GPUI_APP}/Contents/{path}");
        zip.start_file(name("Info.plist"), file(0o644)).unwrap();
        zip.write_all(info(GPUI_APP_ID, version).as_bytes()).unwrap();
        zip.start_file(name("Resources/LICENSE"), file(0o644)).unwrap();
        zip.write_all(b"MPL-2.0").unwrap();
        zip.add_symlink(name("LICENSE"), "Resources/LICENSE", file(0o755))
            .unwrap();
        if let Some(program) = program {
            zip.start_file(name("MacOS/gasho-gpui"), file(0o755)).unwrap();
            zip.write_all(program.as_bytes()).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        Served::new("darwin-arm64-app", "gasho-gpui-darwin-arm64.zip", bytes)
    }

    fn program_in(folder: &Path) -> PathBuf {
        folder.join(GPUI_APP).join("Contents/MacOS/gasho-gpui")
    }

    /// Puts an app of `identifier` in `folder`, as one put in before.
    fn put_app(folder: &Path, identifier: &str, version: &str, program: &str) {
        let at = program_in(folder);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(&at, program).unwrap();
        fs::set_permissions(&at, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(
            folder.join(GPUI_APP).join("Contents/Info.plist"),
            info(identifier, version),
        )
        .unwrap();
    }

    /// Puts the bare program in, as an installer before the app did.
    fn put_bare(gpui: &Gpui, version: &str, program: &str) {
        fs::create_dir_all(&gpui.dir).unwrap();
        fs::write(gpui.dir.join("gasho-gpui"), program).unwrap();
        fs::write(gpui.dir.join(GPUI_VERSION), format!("{version}\n")).unwrap();
    }

    fn command(gpui: &Gpui) -> PathBuf {
        gpui.bin.as_ref().unwrap().join("gasho-gpui")
    }

    /// 1: the app goes in the applications' folder as the zip has it, and the command is the program in it.
    #[test]
    fn the_app_goes_in_the_applications_folder_and_the_command_points_into_it() {
        let root = common::folder("gpui-app-install");
        let gpui = mac(&root);
        let releases = serve(
            "1.122.0",
            vec![Served::bare(MAC, "bare"), app("1.122.0", Some("in the app"))],
        );

        let program = gpui.install(&releases).unwrap();
        let applications = root.join("Applications");
        assert_eq!(program, program_in(&applications));
        assert_eq!(gpui.program(), Some(program.clone()));
        assert_eq!(fs::read_link(command(&gpui)).unwrap(), program);
        assert_eq!(fs::read_to_string(command(&gpui)).unwrap(), "in the app");

        // What it was signed with stays: its permissions, its symbolic links, and no file more.
        let contents = applications.join(GPUI_APP).join("Contents");
        assert_eq!(fs::metadata(&program).unwrap().permissions().mode() & 0o777, 0o755);
        assert_eq!(
            fs::read_link(contents.join("LICENSE")).unwrap(),
            Path::new("Resources/LICENSE")
        );
        assert_eq!(names(&contents), ["Info.plist", "LICENSE", "MacOS", "Resources"]);
        assert_eq!(names(&contents.join("MacOS")), ["gasho-gpui"]);
        assert_eq!(names(&applications), [GPUI_APP]);
        assert!(!gpui.dir.exists());
    }

    /// 2: the user's own folder of applications, when the computer's cannot be written.
    #[test]
    fn the_app_goes_in_the_users_folder_when_the_computers_cannot_be_written() {
        let root = common::folder("gpui-app-home");
        let gpui = mac(&root);
        let applications = root.join("Applications");
        // One that an administrator put there stays, and is not the one that is said.
        put_app(&applications, GPUI_APP_ID, "1.120.0", "an administrator's");
        fs::set_permissions(&applications, fs::Permissions::from_mode(0o555)).unwrap();

        let releases = serve("1.122.0", vec![app("1.122.0", Some("new"))]);
        let put = gpui.install(&releases);
        let version = gpui.version();
        let newer = serve("1.123.0", vec![app("1.123.0", Some("newer"))]);
        let updated = gpui.update(&newer, false);
        fs::set_permissions(&applications, fs::Permissions::from_mode(0o755)).unwrap();

        let program = program_in(&root.join("home/Applications"));
        assert_eq!(put, Ok(program.clone()));
        assert_eq!(version.as_deref(), Some("1.122.0"));
        assert_eq!(updated, Ok(vec![]));
        assert_eq!(gpui.version().as_deref(), Some("1.123.0"));
        assert_eq!(fs::read_link(command(&gpui)).unwrap(), program);
        assert_eq!(fs::read_to_string(&program).unwrap(), "newer");
        assert_eq!(
            fs::read_to_string(program_in(&applications)).unwrap(),
            "an administrator's"
        );
    }

    /// 3: an update of the bare program puts the app in its place.
    #[test]
    fn an_update_puts_the_app_in_place_of_the_bare_program() {
        let root = common::folder("gpui-app-from-bare");
        let gpui = mac(&root);
        put_bare(&gpui, "1.121.0", "bare");
        fs::create_dir_all(gpui.bin.as_ref().unwrap()).unwrap();
        std::os::unix::fs::symlink(gpui.dir.join("gasho-gpui"), command(&gpui)).unwrap();
        let registration = root.join("home/Library/Application Support/gasho/gpui.json");
        fs::create_dir_all(registration.parent().unwrap()).unwrap();
        fs::write(&registration, r#"{"device":{"id":"d1"}}"#).unwrap();

        let releases = serve(
            "1.122.0",
            vec![Served::bare(MAC, "bare"), app("1.122.0", Some("in the app"))],
        );
        assert_eq!(gpui.update(&releases, false), Ok(vec![]));

        let program = program_in(&root.join("Applications"));
        assert_eq!(gpui.program(), Some(program.clone()));
        assert_eq!(fs::read_link(command(&gpui)).unwrap(), program);
        assert!(!gpui.dir.exists(), "{:?}", names(&gpui.dir));
        assert_eq!(fs::read_to_string(&registration).unwrap(), r#"{"device":{"id":"d1"}}"#);
        assert_eq!(names(registration.parent().unwrap()), ["gpui.json"]);
    }

    /// 4: an update that fails, on the way at any point, leaves what was in: the app, or the bare program.
    #[test]
    fn an_update_that_fails_leaves_what_was_in() {
        let size = || {
            let mut app = app("1.122.0", Some("new"));
            app.size -= 1;
            app
        };
        let sha256 = || {
            let mut app = app("1.122.0", Some("new"));
            app.sha256 = "0".repeat(64);
            app
        };
        let not_there = || {
            let mut app = app("1.122.0", Some("new"));
            app.status = 500;
            app
        };
        let without_program = || app("1.122.0", None);
        let whole = || app("1.122.0", Some("new"));
        let cases: [(&str, &dyn Fn() -> Served, bool); 5] = [
            ("size", &size, false),
            ("sha256", &sha256, false),
            ("server", &not_there, false),
            ("program", &without_program, false),
            // The new app is in, and the command cannot be made: ~/.local/bin is a file.
            ("half way", &whole, true),
        ];
        for (case, archive, half_way) in cases {
            for bare in [false, true] {
                let root = common::folder(&format!("gpui-app-fails-{}-{bare}", case.replace(' ', "-")));
                let gpui = mac(&root);
                let applications = root.join("Applications");
                if bare {
                    put_bare(&gpui, "1.121.0", "old");
                } else {
                    put_app(&applications, GPUI_APP_ID, "1.121.0", "old");
                }
                let before = gpui.program().unwrap();
                if half_way {
                    fs::create_dir_all(root.join("home/.local")).unwrap();
                    fs::write(gpui.bin.as_ref().unwrap(), "a file").unwrap();
                }

                // The bare program is in the release too: a zip that is not right is not passed over for it.
                let releases = serve("1.122.0", vec![Served::bare(MAC, "new"), archive()]);
                let updated = gpui.update(&releases, false);
                assert!(updated.is_err(), "{case}, bare: {bare}");
                assert_eq!(gpui.program(), Some(before.clone()), "{case}, bare: {bare}");
                assert_eq!(fs::read_to_string(&before).unwrap(), "old", "{case}, bare: {bare}");
                assert_eq!(gpui.version().as_deref(), Some("1.121.0"), "{case}, bare: {bare}");
                let left: &[&str] = if bare { &[] } else { &[GPUI_APP] };
                assert_eq!(names(&applications), left, "{case}, bare: {bare}");
            }
        }
    }

    /// 5: the bare program goes in, as before, when the release has no app or its zip is not served yet.
    #[test]
    fn the_bare_program_goes_in_when_there_is_no_app() {
        let not_served = || {
            let mut app = app("1.122.0", Some("in the app"));
            app.status = 404;
            app
        };
        for (case, archives) in [
            ("none", vec![Served::bare(MAC, "bare")]),
            ("404", vec![Served::bare(MAC, "bare"), not_served()]),
        ] {
            let root = common::folder(&format!("gpui-app-no-app-{case}"));
            let gpui = mac(&root);
            let releases = serve("1.122.0", archives);
            let program = gpui.dir.join("gasho-gpui");

            assert_eq!(gpui.install(&releases), Ok(program.clone()), "{case}");
            assert_eq!(fs::read_to_string(&program).unwrap(), "bare", "{case}");
            assert_eq!(gpui.version().as_deref(), Some("1.122.0"), "{case}");
            assert_eq!(fs::read_link(command(&gpui)).unwrap(), program, "{case}");
            assert!(names(&root.join("Applications")).is_empty(), "{case}");

            put_bare(&gpui, "1.121.0", "old");
            assert_eq!(gpui.update(&releases, false), Ok(vec![]), "{case}");
            assert_eq!(fs::read_to_string(&program).unwrap(), "bare", "{case}");
            assert_eq!(gpui.version().as_deref(), Some("1.122.0"), "{case}");
        }
    }

    /// 6: another's app of the same name is not replaced.
    #[test]
    fn an_app_of_the_same_name_and_another_identifier_is_not_replaced() {
        let root = common::folder("gpui-app-anothers");
        let gpui = mac(&root);
        let applications = root.join("Applications");
        put_app(&applications, "com.example.other", "9.9.9", "another's");
        put_bare(&gpui, "1.121.0", "old");
        let releases = serve("1.122.0", vec![Served::bare(MAC, "bare"), app("1.122.0", Some("new"))]);

        for why in [
            gpui.install(&releases).unwrap_err(),
            gpui.update(&releases, false).unwrap_err(),
        ] {
            assert!(why.contains(GPUI_APP), "{why}");
        }
        assert_eq!(fs::read_to_string(program_in(&applications)).unwrap(), "another's");
        assert_eq!(names(&applications), [GPUI_APP]);
        assert_eq!(gpui.program(), Some(gpui.dir.join("gasho-gpui")));
        assert_eq!(gpui.version().as_deref(), Some("1.121.0"));

        // Alone there, it is not Gasho.GPUI.
        fs::remove_dir_all(&gpui.dir).unwrap();
        assert_eq!(gpui.program(), None);
        assert_eq!(gpui.version(), None);
    }

    /// 7: the version is the app's own, older than a new release until it is updated to it.
    #[test]
    fn the_version_of_the_app_is_read_and_it_is_updated_to_a_new_one() {
        let root = common::folder("gpui-app-version");
        let gpui = mac(&root);
        assert_eq!(gpui.version(), None);
        gpui.install(&serve("1.122.0", vec![app("1.122.0", Some("one"))]))
            .unwrap();
        let version = gpui.version().unwrap();
        assert_eq!(version, "1.122.0");
        assert!(update::newer("1.123.0", &version));

        let releases = serve("1.123.0", vec![app("1.123.0", Some("two"))]);
        assert_eq!(gpui.update(&releases, false), Ok(vec![]));
        let version = gpui.version().unwrap();
        assert_eq!(version, "1.123.0");
        assert!(!update::newer("1.123.0", &version));
        let program = program_in(&root.join("Applications"));
        assert_eq!(fs::read_to_string(&program).unwrap(), "two");
        assert_eq!(names(&root.join("Applications")), [GPUI_APP]);
    }
}
