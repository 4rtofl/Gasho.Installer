// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The installer's own update (4rtofl/Gasho.Epic#1199), as 「更新する」 of the dashboard's band starts it. What is
//! replaced is what the archive of a release unpacks ([`UNPACKED`]), where the person put it.
//!
//! 1. The installer fetches the new release from GitHub, checks it against its manifest, unpacks it in a folder beside
//!    itself ([`work_dir`]) and sees that its program runs ([`prepare`]). Until here, a failure changes nothing.
//! 2. It starts itself again with [`REPLACE`], and ends. The second one waits for that end, moves the version in to the
//!    folder and the new one to its place, and opens it with [`UPDATED`] ([`replace`]).
//! 3. The new version says in the folder that its window is open, and removes the folder with the version before
//!    ([`settle`]). When it does not say so in time, the one that waits puts the version before back and opens it with
//!    [`NOT_UPDATED`].
//!
//! The installer holds a lock ([`lock_path`]) from the first step until it ends, and the one that replaces it from then
//! until it ends itself: one update goes at a time, and each knows from the lock that the other has ended. A later
//! version is opened by an earlier one, so the arguments and the folder's names stay as they are.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};
use std::{fs, io, thread};

use crate::update::Way;
use crate::{release, ssh, state};

/// Where the installer's releases are: `<this>/installer-v<version>/<file>`.
const DOWNLOADS: &str = "https://github.com/4rtofl/Gasho.Installer/releases/download";

/// `--replace <installed> <version>`: puts the new version in the place of `installed` ([`replace`]).
pub const REPLACE: &str = "--replace";
/// `--updated <folder>`: opens the window, as the new version; `folder` is [`work_dir`].
pub const UPDATED: &str = "--updated";
/// `--not-updated <why>`: opens the window, as the version put back, and says why.
pub const NOT_UPDATED: &str = "--not-updated";

/// The installer's program.
const PROGRAM: &str = if cfg!(windows) {
    "gasho-installer.exe"
} else {
    "gasho-installer"
};
/// What the archive of a release unpacks on this computer: the app on macOS, else the program.
pub const UNPACKED: &str = if cfg!(target_os = "macos") {
    "Gasho Installer.app"
} else {
    PROGRAM
};

/// The folder of an update, beside what it replaces: a rename between them stays on one disk.
const WORK: &str = ".gasho-installer-update";
/// In [`WORK`], the folder of the new version, until it goes in.
const NEW: &str = "new";
/// In [`WORK`], the folder of the version before, once the new one is in.
const PREVIOUS: &str = "previous";
/// In [`WORK`], the file that says the new version's window is open.
const OPENED: &str = "opened";

/// How long the one before has to end, once it said it does.
const ENDS: Duration = Duration::from_secs(60);
/// How long the new version has to open its window.
const OPENS: Duration = Duration::from_secs(60);
/// How long to try again what another process stops for a moment.
const RETRIES: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(200);

fn is_app(installed: &Path) -> bool {
    installed.extension() == Some(OsStr::new("app"))
}

/// The program of `installed`: the one in the app, or itself.
pub fn program_in(installed: &Path) -> PathBuf {
    if is_app(installed) {
        installed.join("Contents").join("MacOS").join(PROGRAM)
    } else {
        installed.to_owned()
    }
}

/// The folder of the update of `installed`.
pub fn work_dir(installed: &Path) -> PathBuf {
    installed.with_file_name(WORK)
}

/// The new version, ready to take the place of `installed`.
pub fn staged(installed: &Path) -> PathBuf {
    work_dir(installed)
        .join(NEW)
        .join(installed.file_name().unwrap_or_default())
}

/// The version before, once the new one is in the place of `installed`.
fn kept(installed: &Path) -> PathBuf {
    work_dir(installed)
        .join(PREVIOUS)
        .join(installed.file_name().unwrap_or_default())
}

/// The file an update holds a lock on, beside installer.json.
pub fn lock_path() -> Result<PathBuf, String> {
    let settings = state::path().map_err(|e| e.to_string())?;
    Ok(settings.with_file_name("installer-update.lock"))
}

/// What the archive of a release unpacked, `program` being the program in it; `None` when it did not come from one.
fn unpacked(program: &Path) -> Option<&Path> {
    if program.file_name()? != PROGRAM {
        return None;
    }
    if !cfg!(target_os = "macos") {
        return Some(program);
    }
    let app = program.ancestors().nth(3)?;
    (is_app(app) && program_in(app) == program && app.join("Contents").join("Info.plist").is_file()).then_some(app)
}

/// Whether the folder `installed` is in can be written.
fn replaceable(installed: &Path) -> bool {
    let probe = installed.with_file_name(format!("{WORK}.{}", std::process::id()));
    fs::create_dir(&probe).and_then(|()| fs::remove_dir(&probe)).is_ok()
}

/// How a new release of the installer whose program is `program` goes in.
pub fn way(program: &Path) -> Way {
    let Some(installed) = unpacked(program) else {
        return Way::Page;
    };
    // macOS runs an app that was downloaded, and not moved since, from a read-only copy of its own.
    let translocated = installed
        .components()
        .any(|part| part.as_os_str() == "AppTranslocation");
    if cfg!(target_os = "macos") && translocated {
        return Way::Move;
    }
    if replaceable(installed) {
        Way::Replace
    } else {
        Way::Page
    }
}

/// Tries `run` again while a program it has just written, or one that has just ended, is still in use.
fn retry<T>(busy: impl Fn(&io::Error) -> bool, mut run: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let started = Instant::now();
    loop {
        match run() {
            Err(e) if busy(&e) && started.elapsed() < RETRIES => thread::sleep(PAUSE),
            done => return done,
        }
    }
}

/// Renames `from` to `to`. Windows refuses to for a moment after a program there ended, or while it is scanned.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    retry(|_| cfg!(windows), || fs::rename(from, to))
}

/// What `program` says it is: `gasho-installer 1.118.0`.
fn says(program: &Path) -> Result<String, String> {
    // A process forked while the program was unpacked holds it open for writing until it runs its own.
    let busy = |e: &io::Error| e.kind() == io::ErrorKind::ExecutableFileBusy;
    let output = retry(busy, || {
        ssh::command(program)
            .arg("--version")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
    })
    .map_err(|e| format!("新しい版を動かせません: {e}"))?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Fetches the release `version` at `downloads`, checks it and unpacks it as [`staged`].
fn stage(downloads: &str, version: &str, installed: &Path) -> Result<(), String> {
    let platform = release::this_platform().ok_or_else(|| "この機器向けのインストーラーはありません".to_owned())?;
    let folder = format!("{downloads}/installer-v{version}");
    let agent = release::agent();
    let manifest = release::manifest(&agent, &format!("{folder}/manifest.json"))?;
    if manifest.version != version {
        return Err(format!("{folder} の manifest は {} のものです", manifest.version));
    }
    let (archive, bytes) = release::archive(&agent, &manifest, platform, &folder)?;

    let into = work_dir(installed).join("unpacked");
    release::unpack(&bytes, &archive.file, &into)?;
    let new = staged(installed);
    let moved = fs::create_dir_all(work_dir(installed).join(NEW)).and_then(|()| rename(&into.join(UNPACKED), &new));
    moved.map_err(|e| format!("{} の {UNPACKED} を {} に置けません: {e}", archive.file, new.display()))?;
    let program = program_in(&new);
    release::executable(&program)?;
    let said = says(&program)?;
    if said != format!("gasho-installer {version}") {
        return Err(format!("新しい版が、{version} ではなく「{said}」と答えました"));
    }
    Ok(())
}

/// Makes the release `version` at `downloads` ready to take the place of `installed`, holding `lock`: as long as the
/// file it returns is open. When it fails, nothing is left of it.
pub fn prepare(downloads: &str, version: &str, installed: &Path, lock: &Path) -> Result<fs::File, String> {
    let held = release::hold(lock, Duration::ZERO)?.ok_or_else(|| "ほかのインストーラーが更新しています".to_owned())?;
    let work = work_dir(installed);
    // What an update that was cut off left.
    if let Err(e) = fs::remove_dir_all(&work)
        && e.kind() != io::ErrorKind::NotFound
    {
        return Err(format!("{} を消せません: {e}", work.display()));
    }
    stage(downloads, version, installed).inspect_err(|_| {
        let _ = fs::remove_dir_all(&work);
    })?;
    Ok(held)
}

/// 「更新する」: makes the release `version` ready and starts the one that puts it in, which waits for this installer to
/// end. Whoever calls this ends it once it returns `Ok`.
pub fn update(version: &str) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|e| format!("インストーラーの置き場が分かりません: {e}"))?;
    let installed = unpacked(&program)
        .filter(|_| way(&program) == Way::Replace)
        .ok_or_else(|| format!("{} は置き換えられません", program.display()))?;
    let held = prepare(DOWNLOADS, version, installed, &lock_path()?)?;
    release::detached(&program)
        .arg(REPLACE)
        .arg(installed)
        .arg(version)
        .spawn()
        .map_err(|e| {
            let _ = fs::remove_dir_all(work_dir(installed));
            format!("{} を起動できません: {e}", program.display())
        })?;
    // The one started waits for the lock, which goes with this process.
    std::mem::forget(held);
    Ok(())
}

/// Opens `installed` with `args`, to go on after this ends. An app is opened by macOS's `open`, as Finder does; with
/// `wait`, the process returned ends with the app.
fn open(installed: &Path, args: [&OsStr; 2], wait: bool) -> Result<Child, String> {
    let mut command = if is_app(installed) {
        let mut open = release::detached(Path::new("/usr/bin/open"));
        open.arg("-n");
        if wait {
            open.arg("-W");
        }
        open.arg(installed).arg("--args");
        open
    } else {
        release::detached(installed)
    };
    command
        .args(args)
        .spawn()
        .map_err(|e| format!("{} を起動できません: {e}", installed.display()))
}

/// Ends the new version at `installed` that `child` opened.
fn stop(installed: &Path, child: &mut Child) {
    if is_app(installed) {
        // The app is no child of `open`'s: ps names it by the path its program was started at. This process was started
        // there too, before the new version went in.
        let this = std::process::id().to_string();
        let program = fs::canonicalize(program_in(installed)).ok();
        let listed = ssh::command("ps").args(["-axo", "pid=,comm="]).output();
        let listed = listed.map(|out| String::from_utf8_lossy(&out.stdout).into_owned());
        for line in listed.unwrap_or_default().lines() {
            if let Some((pid, path)) = line.trim().split_once(' ')
                && pid != this
                && program.is_some()
                && fs::canonicalize(path.trim()).ok() == program
            {
                let _ = ssh::command("kill").args(["-KILL", pid]).status();
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Opens the new version at `installed` and waits for it to say its window is open, for as long as `opens`.
fn open_new(installed: &Path, opens: Duration) -> Result<(), String> {
    let work = work_dir(installed);
    let opened = work.join(OPENED);
    let mut child = open(installed, [UPDATED.as_ref(), work.as_os_str()], true)?;
    let started = Instant::now();
    loop {
        // Read before the file: one that said so and ended since is open all the same.
        let ended = child.try_wait().map_err(|e| e.to_string())?.is_some();
        if opened.is_file() {
            if is_app(installed) {
                // `open`, which waits for the app to end; the app goes on.
                let _ = child.kill();
                let _ = child.wait();
            }
            return Ok(());
        }
        if ended {
            return Err("新しい版が、開く前に終わりました".to_owned());
        }
        if started.elapsed() >= opens {
            stop(installed, &mut child);
            return Err(format!("新しい版が、{} 秒のうちに開きませんでした", opens.as_secs()));
        }
        thread::sleep(PAUSE);
    }
}

/// Moves `installed` to [`kept`], and [`staged`] to its place.
fn put_in(installed: &Path) -> io::Result<()> {
    let kept = kept(installed);
    fs::create_dir_all(work_dir(installed).join(PREVIOUS))?;
    rename(installed, &kept)?;
    rename(&staged(installed), installed).inspect_err(|_| {
        let _ = rename(&kept, installed);
    })
}

/// Moves [`kept`] back to the place of `installed`.
fn put_back(installed: &Path) -> io::Result<()> {
    rename(installed, &work_dir(installed).join("failed"))?;
    rename(&kept(installed), installed)
}

/// Puts [`staged`], the version `version`, in the place of `installed` once the installer that holds `lock` ends, and
/// opens it. When it cannot, or its window is not open within `opens`, the version before is back in its place and
/// opened again.
pub fn replace(installed: &Path, version: &str, lock: &Path, opens: Duration) -> Result<(), String> {
    let _held = release::hold(lock, ENDS)?.ok_or_else(|| "インストーラーが終わりませんでした".to_owned())?;
    let put = put_in(installed).map_err(|e| format!("{} を置き換えられません: {e}", installed.display()));
    let replaced = put.and_then(|()| {
        open_new(installed, opens).map_err(|why| match put_back(installed) {
            Ok(()) => why,
            Err(e) => format!("{why}。前の版にも戻せませんでした: {e}"),
        })
    });
    let Err(why) = replaced else {
        return Ok(());
    };
    let why = format!("{version} に更新できなかったので、前の版を開き直しました: {why}");
    open(installed, [NOT_UPDATED.as_ref(), why.as_ref()], false)?;
    Err(why)
}

/// [`REPLACE`] of the program.
pub fn run(installed: &Path, version: &str) -> Result<(), String> {
    replace(installed, version, &lock_path()?, OPENS)
}

/// Removes what an update left beside `installed`, once no other holds `lock`, for as long as `wait`.
pub fn tidy(installed: &Path, lock: &Path, wait: Duration) {
    let work = work_dir(installed);
    if !work.is_dir() {
        return;
    }
    if let Ok(Some(_held)) = release::hold(lock, wait) {
        // On Windows, the program of the one that replaced it is in the folder, and in use until it has quite ended.
        let _ = retry(|_| work.is_dir(), || fs::remove_dir_all(&work));
    }
}

/// What the installer does once its window is open: says so in `updated`, the folder [`UPDATED`] names, and removes what
/// an update left. One an update opened (`after_update`) waits for the one that opened it to end.
pub fn settle(updated: Option<&Path>, after_update: bool) {
    if let Some(work) = updated {
        let _ = fs::write(work.join(OPENED), "");
    }
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    if let (Some(installed), Ok(lock)) = (unpacked(&program), lock_path()) {
        tidy(installed, &lock, if after_update { ENDS } else { Duration::ZERO });
    }
}
