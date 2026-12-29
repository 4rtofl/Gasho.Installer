// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! 完了の条件 of the installer's own update (4rtofl/Gasho.Epic#1199): a new version put in the place of the one that ended
//! and opened (1, with programs of the test's own; scripts/self-update.ts does it with the release's), an archive that
//! is not the manifest's or not whole left out (2), the version before put back when the new one does not open (3), and
//! 「開く」 where the installer cannot replace itself (4). What the table offers is in tests/dashboard.rs.

mod common;

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use gasho_installer::update::Way;
use gasho_installer::{release, self_update};
use sha2::{Digest, Sha256};

const FILE: &str = "gasho-installer-test.tar.gz";

/// An installer in `dir` whose program is `text`, as the archive of a release unpacks it on this computer.
fn unpacked(dir: &Path, text: &str) -> PathBuf {
    let installed = dir.join(self_update::UNPACKED);
    let program = self_update::program_in(&installed);
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(&program, text).unwrap();
    if installed != program {
        fs::write(installed.join("Contents").join("Info.plist"), "").unwrap();
    }
    installed
}

/// The archive of a release whose program is `text`.
fn archive(text: &str) -> Vec<u8> {
    let program = self_update::program_in(Path::new(self_update::UNPACKED));
    common::tar_gz(program.to_str().unwrap(), text.as_bytes())
}

/// A program that answers `--version` as the installer of `version` does.
fn answering(version: &str) -> String {
    format!("#!/bin/sh\necho \"gasho-installer {version}\"\n")
}

/// A release 1.111.0 with `archive`, whose manifest says `version`, and `size` and the SHA-256 of `of`.
fn release(archive: &[u8], version: &str, size: usize, of: &[u8]) -> Vec<(&'static str, u16, Vec<u8>)> {
    let sha256 = Sha256::digest(of).iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    let platform = release::this_platform().unwrap_or("none");
    let manifest = serde_json::json!({
        "version": version,
        "platforms": { platform: { "file": FILE, "sha256": sha256, "size": size } },
    });
    vec![
        (
            "/installer-v1.111.0/manifest.json",
            200,
            manifest.to_string().into_bytes(),
        ),
        ("/installer-v1.111.0/gasho-installer-test.tar.gz", 200, archive.to_vec()),
    ]
}

/// The names in `dir`.
fn names(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect()
}

#[test]
fn an_archive_that_is_not_the_manifests_or_not_whole_is_not_put_in() {
    if release::this_platform().is_none() {
        return;
    }
    // Its program answers the version asked for, as the one that goes in does in
    // `a_new_version_is_made_ready_beside_the_one_in`: left unchecked, the archive would go in here too.
    let new = archive(&answering("1.111.0"));
    let size = new.len();
    let more = size + 1;
    let cut = "/installer-v1.111.0/gasho-installer-test.tar.gz";
    let releases = [
        (
            "the SHA-256",
            common::http(release(&new, "1.111.0", size, b"other")),
            format!("{FILE} の SHA-256 が manifest と違います"),
        ),
        (
            "the size",
            common::http(release(&new, "1.111.0", more, &new)),
            format!("{FILE} は {size} バイトで、manifest の {more} バイトと違います"),
        ),
        (
            "cut off",
            common::http_cut(release(&new, "1.111.0", size, &new), cut),
            format!("{FILE} を読めません"),
        ),
        (
            "the version",
            common::http(release(&new, "1.110.0", size, &new)),
            "manifest は 1.110.0 のものです".to_owned(),
        ),
        (
            "no release",
            common::http(vec![]),
            "manifest.json が 404 を返しました".to_owned(),
        ),
    ];
    for (what, base, because) in releases {
        let root = common::folder("self-update-refused");
        let dir = root.join("apps");
        let installed = unpacked(&dir, "old");
        let why = self_update::prepare(&base, "1.111.0", &installed, &root.join("lock")).expect_err(what);
        assert!(why.contains(&because), "{what}: {why}");
        // The version in is as it was, and nothing is left beside it.
        let program = self_update::program_in(&installed);
        assert_eq!(fs::read_to_string(program).unwrap(), "old", "{what}");
        assert_eq!(names(&dir), [self_update::UNPACKED], "{what}");
    }
}

#[test]
fn an_update_does_not_start_while_another_goes_on() {
    let root = common::folder("self-update-lock");
    let installed = unpacked(&root.join("apps"), "old");
    let lock = root.join("lock");
    let other = fs::File::create(&lock).unwrap();
    other.lock().unwrap();
    let new = archive("new");
    let base = common::http(release(&new, "1.111.0", new.len(), &new));
    let why = self_update::prepare(&base, "1.111.0", &installed, &lock).unwrap_err();
    assert!(why.contains("ほかのインストーラー"), "{why}");
}

#[test]
fn the_installer_replaces_itself_only_as_a_release_unpacks_it() {
    let dir = common::folder("self-update-way");
    let program = self_update::program_in(&unpacked(&dir, "old"));
    assert_eq!(self_update::way(&program), Way::Replace);
    // Asking leaves nothing behind.
    assert_eq!(names(&dir), [self_update::UNPACKED]);

    let renamed = program.with_file_name("another-program");
    fs::copy(&program, &renamed).unwrap();
    assert_eq!(self_update::way(&renamed), Way::Page);

    // Where macOS runs an app opened where it was downloaded.
    let moved = dir.join("AppTranslocation").join("0A1B").join("d");
    let program = self_update::program_in(&unpacked(&moved, "old"));
    let way = if cfg!(target_os = "macos") {
        Way::Move
    } else {
        Way::Replace
    };
    assert_eq!(self_update::way(&program), way);
}

/// With shell scripts in place of the installer's programs.
#[cfg(unix)]
mod with_programs {
    use std::os::unix::fs::PermissionsExt;
    use std::thread;
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn where_it_cannot_write_the_installer_does_not_replace_itself() {
        let dir = common::folder("self-update-read-only");
        let program = self_update::program_in(&unpacked(&dir, "old"));
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
        let way = self_update::way(&program);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(way, Way::Page);
    }

    #[test]
    fn a_new_version_is_made_ready_beside_the_one_in() {
        if release::this_platform().is_none() {
            return;
        }
        for (version, ready) in [("1.111.0", true), ("1.110.0", false)] {
            let root = common::folder("self-update-ready");
            let dir = root.join("apps");
            let installed = unpacked(&dir, "old");
            let new = archive(&answering(version));
            let base = common::http(release(&new, "1.111.0", new.len(), &new));
            let held = self_update::prepare(&base, "1.111.0", &installed, &root.join("lock"));
            assert_eq!(held.is_ok(), ready, "{version}: {held:?}");
            // The program unpacked is the one that is to go in, and the one in is as it was.
            let staged = self_update::program_in(&self_update::staged(&installed));
            assert_eq!(staged.is_file(), ready, "{version}");
            let program = self_update::program_in(&installed);
            assert_eq!(fs::read_to_string(program).unwrap(), "old", "{version}");
        }
    }

    /// A program that does `updated` when it is opened as the new version (its folder of work is `$2`), and else keeps
    /// what it was opened with in `<itself>.opened`.
    fn stand_in(updated: &str) -> String {
        format!(
            "#!/bin/sh\ncase \"$1\" in\n--updated) {updated} ;;\n\
             *) echo \"$*\" > \"$0.part\" && mv \"$0.part\" \"$0.opened\" ;;\nesac\n"
        )
    }

    /// The version in at `<dir>/gasho-installer` and a new one ready beside it, which does `updated` when opened: where
    /// they are, and their texts.
    fn ready(dir: &Path, updated: &str) -> (PathBuf, String, String) {
        let installed = dir.join("gasho-installer");
        let staged = self_update::staged(&installed);
        fs::create_dir_all(staged.parent().unwrap()).unwrap();
        let (old, new) = (stand_in("exit 3"), stand_in(updated));
        common::program(&installed, &old);
        common::program(&staged, &new);
        (installed, old, new)
    }

    /// What is in the file at `path`, once it is there.
    fn wait_for(path: &Path) -> String {
        let started = Instant::now();
        while !path.is_file() {
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "{} is not there",
                path.display()
            );
            thread::sleep(Duration::from_millis(50));
        }
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn the_new_version_goes_in_once_the_installer_ended_and_opens() {
        let root = common::folder("self-update-replace");
        let (installed, old, new) = ready(&root.join("apps"), r#": > "$2/opened""#);
        let lock = root.join("lock");

        // The installer that asked for the update holds the lock until it ends.
        let asked = fs::File::create(&lock).unwrap();
        asked.lock().unwrap();
        let ending = {
            let installed = installed.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(600));
                let before = fs::read_to_string(&installed).unwrap();
                drop(asked);
                before
            })
        };
        let replaced = self_update::replace(&installed, "1.111.0", &lock, Duration::from_secs(20));
        assert_eq!(replaced, Ok(()));
        assert_eq!(ending.join().unwrap(), old);
        assert_eq!(fs::read_to_string(&installed).unwrap(), new);

        // The version before stays until the new one, open, removes it.
        assert!(self_update::work_dir(&installed).is_dir());
        self_update::tidy(&installed, &lock, Duration::from_secs(5));
        assert_eq!(names(&root.join("apps")), ["gasho-installer"]);
    }

    #[test]
    fn a_new_version_that_does_not_open_gives_its_place_back_to_the_one_before() {
        for (what, updated) in [("ends", "exit 1"), ("hangs", "exec sleep 60")] {
            let root = common::folder("self-update-back");
            let (installed, old, _) = ready(&root.join("apps"), updated);
            let lock = root.join("lock");
            let replaced = self_update::replace(&installed, "1.111.0", &lock, Duration::from_secs(2));
            let why = replaced.unwrap_err();
            assert!(why.contains("1.111.0"), "{what}: {why}");
            assert_eq!(fs::read_to_string(&installed).unwrap(), old, "{what}");
            // It is opened again, and told why.
            let opened = wait_for(&installed.with_file_name("gasho-installer.opened"));
            assert_eq!(opened.trim(), format!("--not-updated {why}"), "{what}");
        }
    }
}
