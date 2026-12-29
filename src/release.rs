// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! Gasho.GPUI's and Gasho.Senju's releases, on this computer: `<releases>/latest.json` says the version and each
//! machine's archive (its file, size and SHA-256, as their scripts/pack.ts write it), and the archive is at
//! `<releases>/<version>/<file>`. An archive whose size or SHA-256 is not the manifest's is not unpacked.
//!
//! - Gasho.GPUI ([`Gpui`]) goes in `~/.local/share/gasho/gpui/` (`$XDG_DATA_HOME`), with the command
//!   `~/.local/bin/gasho-gpui` and, on Linux, its entry among the desktop's applications; on Windows in
//!   `%LOCALAPPDATA%\Programs\gasho-gpui\`. Its version is written beside it ([`GPUI_VERSION`]): its program says none.
//!   On a Mac it goes in `/Applications` as an app ([`GPUI_APP`]), whose Info.plist says its version, and the command
//!   points into it: Finder opens a bare program in Terminal (4rtofl/Gasho.Epic#1441). It is registered with gasho-hub
//!   as a browser is, and the registration is written into its gpui.json.
//! - Senju on Windows goes in `%LOCALAPPDATA%\Programs\gasho-senju\`, registers itself, and starts at each logon
//!   (Senju's install.sh does all this on the others: [`crate::install::senju`]).
//!
//! The installer's own releases have the same manifest and archives, on GitHub: [`crate::self_update`] takes them with
//! [`manifest`] and [`archive`].
//!
//! Each is updated in its folder from the dashboard ([`Gpui::update`], [`update_senju_windows`]): the one that runs is
//! closed first and opened again after, and its registration stays.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{fs, io, thread};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::install;
use crate::ssh::{self, Ssh};
use crate::state::{self, Registration};

pub const GPUI: &str = "https://gasho.4rtofl.org/gpui";
pub const SENJU: &str = "https://gasho.4rtofl.org/senju";
/// Gasho.GPUI's and Gasho.Senju's cookie of a registered browser: `<deviceId>.<token>`.
const DEVICE_COOKIE: &str = "gasho_device";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Manifest {
    pub version: String,
    pub platforms: BTreeMap<String, Archive>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Archive {
    pub file: String,
    pub sha256: String,
    pub size: u64,
}

/// This computer's name in the archives: `darwin-arm64`, `linux-x64`, `windows-x64`.
pub fn this_platform() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some("darwin-arm64"),
        ("linux", "x86_64") => Some("linux-x64"),
        ("windows", "x86_64") => Some("windows-x64"),
        _ => None,
    }
}

/// Hands every status back, so that gasho-hub's `{"error"}` can be read; a large archive is not cut off by a limit on
/// the whole request, but fails once the connection says nothing for a minute.
pub(crate) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .build()
        .into()
}

/// What is at `url`: `None` when the server has nothing there (404).
fn find(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Option<Vec<u8>>, String> {
    let mut response = agent
        .get(url)
        .call()
        .map_err(|e| format!("{url} につながりません: {e}"))?;
    let status = response.status().as_u16();
    if status == 404 {
        return Ok(None);
    }
    if status != 200 {
        return Err(format!("{url} が {status} を返しました"));
    }
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map(Some)
        .map_err(|e| format!("{url} を読めません: {e}"))
}

pub(crate) fn get(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>, String> {
    find(agent, url, limit)?.ok_or_else(|| format!("{url} が 404 を返しました"))
}

/// The manifest at `url`.
pub(crate) fn manifest(agent: &ureq::Agent, url: &str) -> Result<Manifest, String> {
    let bytes = get(agent, url, 1 << 20)?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{url} が読めません: {e}"))
}

/// Whether `bytes` are the archive the manifest says.
pub fn check(bytes: &[u8], archive: &Archive) -> Result<(), String> {
    if bytes.len() as u64 != archive.size {
        return Err(format!(
            "{} は {} バイトで、manifest の {} バイトと違います",
            archive.file,
            bytes.len(),
            archive.size
        ));
    }
    let sha256 = Sha256::digest(bytes).iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    if !sha256.eq_ignore_ascii_case(&archive.sha256) {
        return Err(format!(
            "{} の SHA-256 が manifest と違います（{sha256}）",
            archive.file
        ));
    }
    Ok(())
}

/// The archive of `platform` that `manifest` names, from the release's folder at `folder`, checked.
pub(crate) fn archive(
    agent: &ureq::Agent,
    manifest: &Manifest,
    platform: &str,
    folder: &str,
) -> Result<(Archive, Vec<u8>), String> {
    let archive = manifest
        .platforms
        .get(platform)
        .cloned()
        .ok_or_else(|| format!("{folder} に {platform} 向けのものがありません"))?;
    let bytes = get(agent, &format!("{folder}/{}", archive.file), archive.size + 1)?;
    check(&bytes, &archive)?;
    Ok((archive, bytes))
}

/// The version and the archive of `platform` of the latest release at `releases`, checked.
fn fetch(agent: &ureq::Agent, releases: &str, platform: &str) -> Result<(String, Archive, Vec<u8>), String> {
    let manifest = manifest(agent, &format!("{releases}/latest.json"))?;
    let folder = format!("{releases}/{}", manifest.version);
    let (archive, bytes) = archive(agent, &manifest, platform, &folder)?;
    Ok((manifest.version, archive, bytes))
}

/// Unpacks an archive (`.zip`, else `.tar.gz`) into `dir`, in place of what is there: into a folder beside it first,
/// so that `dir` is never left half unpacked.
pub fn unpack(bytes: &[u8], file: &str, dir: &Path) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| format!("{file} を {} に展開できません: {e}", dir.display());
    let parent = dir.parent().ok_or_else(|| fail(&"上のフォルダがありません"))?;
    fs::create_dir_all(parent).map_err(|e| fail(&e))?;
    let mut name = dir.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.new", std::process::id()));
    let staging = parent.join(name);
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|e| fail(&e))?;
    let unpacked = if file.ends_with(".zip") {
        zip::ZipArchive::new(Cursor::new(bytes))
            .and_then(|mut archive| archive.extract(&staging))
            .map_err(|e| fail(&e))
    } else {
        tar::Archive::new(flate2::read::GzDecoder::new(bytes))
            .unpack(&staging)
            .map_err(|e| fail(&e))
    };
    let replaced = unpacked.and_then(|()| {
        if let Err(e) = fs::remove_dir_all(dir)
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(fail(&e));
        }
        fs::rename(&staging, dir).map_err(|e| fail(&e))
    });
    if replaced.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    replaced
}

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home() -> Result<PathBuf, String> {
    crate::hosts::home().ok_or_else(|| "ホームフォルダが分かりません".to_owned())
}

/// `%LOCALAPPDATA%\Programs\<name>`: where a program the user installs for themselves goes on Windows.
fn windows_programs(name: &str) -> Result<PathBuf, String> {
    let local = var("LOCALAPPDATA").ok_or_else(|| "LOCALAPPDATA が分かりません".to_owned())?;
    Ok(local.join("Programs").join(name))
}

/// The folder of Gasho.GPUI's program on this computer.
fn gpui_dir() -> Result<PathBuf, String> {
    if cfg!(windows) {
        return windows_programs("gasho-gpui");
    }
    let data = match var("XDG_DATA_HOME") {
        Some(data) => data,
        None => home()?.join(".local").join("share"),
    };
    Ok(data.join("gasho").join("gpui"))
}

/// The file in the folder of Gasho.GPUI's program that says the version the installer put in. An app has none, which
/// would break its signature.
pub const GPUI_VERSION: &str = "version";

/// The name of Gasho.GPUI's program, and of its process.
const GPUI_PROGRAM: &str = if cfg!(windows) { "gasho-gpui.exe" } else { "gasho-gpui" };
/// Gasho.GPUI's app on a Mac: what the archive `<platform>-app` of a release has.
pub const GPUI_APP: &str = "Gasho Canary.app";
/// The `CFBundleIdentifier` of [`GPUI_APP`] (Gasho.GPUI's `edition::BUNDLE_ID`). An app of the same name with another is
/// someone else's.
pub const GPUI_APP_ID: &str = "org.4rtofl.gasho-gpui-canary";
/// The name of Senju's program on Windows, and of its process.
const SENJU_WINDOWS: &str = "gasho-senju.exe";

/// The version of Gasho.GPUI on this computer, once it is in: empty when nothing says it.
pub fn gpui_version() -> Option<String> {
    Gpui::here().ok()?.version()
}

/// This computer's name, as gasho-hub shows the device.
fn computer_name() -> String {
    ssh::command("hostname")
        .stdin(Stdio::null())
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Gasho.GPUI".to_owned())
}

/// The `(deviceId, token)` of the `gasho_device` cookie among `Set-Cookie` headers, as Gasho.GPUI's `hub::device_cookie`.
fn device_cookie<'a>(set_cookies: impl IntoIterator<Item = &'a str>) -> Option<(String, String)> {
    set_cookies.into_iter().find_map(|header| {
        let (key, value) = header.split(';').next()?.split_once('=')?;
        if key.trim() != DEVICE_COOKIE {
            return None;
        }
        let (id, token) = value.trim().split_once('.')?;
        (!id.is_empty() && !token.is_empty()).then(|| (id.to_owned(), token.to_owned()))
    })
}

/// Registers this computer with gasho-hub at `server` and a registration code, as Gasho.GPUI's `hub::pair` does.
fn pair(agent: &ureq::Agent, server: &str, code: &str) -> Result<Registration, String> {
    let asked = computer_name();
    let body = serde_json::json!({ "kind": "browser", "name": asked, "code": code }).to_string();
    let mut response = agent
        .post(format!("{server}/api/pair"))
        .header("content-type", "application/json")
        .send(body)
        .map_err(|e| format!("gasho-hub につながりません: {e}"))?;
    let status = response.status().as_u16();
    if status != 201 {
        let error = response
            .body_mut()
            .read_to_string()
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|json| json.get("error")?.as_str().map(str::to_owned));
        return Err(match error {
            Some(error) => format!("gasho-hub が {status} を返しました: {error}"),
            None => format!("gasho-hub が {status} を返しました"),
        });
    }
    let (device_id, token) = device_cookie(
        response
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|value| value.to_str().ok()),
    )
    .ok_or_else(|| "gasho-hub の答えに gasho_device の Cookie がありません".to_owned())?;
    let name = response
        .body_mut()
        .read_to_string()
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|json| json.get("name")?.as_str().map(str::to_owned))
        .unwrap_or(asked);
    Ok(Registration {
        server: server.to_owned(),
        device_id,
        token,
        name,
    })
}

/// Makes `program` the command `<bin>/<name>`, in place of one there, which stays when this fails.
#[cfg(unix)]
fn link_command(program: &Path, bin: &Path, name: &str) -> Result<(), String> {
    fs::create_dir_all(bin).map_err(|e| format!("{} を作れません: {e}", bin.display()))?;
    let link = bin.join(name);
    let new = bin.join(format!(".{name}.{}.new", std::process::id()));
    let _ = fs::remove_file(&new);
    std::os::unix::fs::symlink(program, &new).map_err(|e| format!("{} を作れません: {e}", link.display()))?;
    fs::rename(&new, &link).map_err(|e| {
        let _ = fs::remove_file(&new);
        format!("{} を置き換えられません: {e}", link.display())
    })
}

/// Gasho.GPUI's entry among the applications of a Linux desktop.
#[cfg(target_os = "linux")]
fn desktop_entry(program: &Path) -> Result<(), String> {
    let data = match var("XDG_DATA_HOME") {
        Some(data) => data,
        None => home()?.join(".local").join("share"),
    };
    let dir = data.join("applications");
    fs::create_dir_all(&dir).map_err(|e| format!("{} を作れません: {e}", dir.display()))?;
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Gasho\nExec=\"{}\"\nTerminal=false\nCategories=Development;\n\
         StartupWMClass=gasho-gpui\n",
        program.display()
    );
    let file = dir.join("gasho-gpui.desktop");
    fs::write(&file, entry).map_err(|e| format!("{} を書けません: {e}", file.display()))
}

/// Makes `program` one to run.
#[cfg(unix)]
pub(crate) fn executable(program: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(program, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("{} を動かせるようにできません: {e}", program.display()))
}

/// Windows runs a program by its name.
#[cfg(not(unix))]
pub(crate) fn executable(_program: &Path) -> Result<(), String> {
    Ok(())
}

/// The text of `key` in the Info.plist of `app`, an XML one as Gasho.GPUI's is (its macos/scripts/bundle.sh).
fn info(app: &Path, key: &str) -> Option<String> {
    let text = fs::read_to_string(app.join("Contents").join("Info.plist")).ok()?;
    let (_, after) = text.split_once(&format!("<key>{key}</key>"))?;
    let (value, _) = after.trim_start().strip_prefix("<string>")?.split_once("</string>")?;
    Some(value.trim().to_owned())
}

/// Gasho.GPUI's program in `app`.
fn program_in(app: &Path) -> PathBuf {
    app.join("Contents").join("MacOS").join(GPUI_PROGRAM)
}

/// The app that `program` is Gasho.GPUI's program in, if it is in one.
fn app_of(program: &Path) -> Option<&Path> {
    program.ancestors().nth(3).filter(|app| app.ends_with(GPUI_APP))
}

/// Whether `program` is a file to run.
fn runs(program: &Path) -> bool {
    #[cfg(unix)]
    let to_run = |file: &fs::Metadata| std::os::unix::fs::PermissionsExt::mode(&file.permissions()) & 0o111 != 0;
    #[cfg(not(unix))]
    let to_run = |_: &fs::Metadata| true;
    fs::metadata(program).is_ok_and(|file| file.is_file() && to_run(&file))
}

/// Unpacks the zip of an app into `dir`, an empty folder, as it was signed: on a Mac with ditto, which writes back what
/// it put in the zip beside the files.
fn unpack_app(bytes: &[u8], dir: &Path) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return zip::ZipArchive::new(Cursor::new(bytes))
            .and_then(|mut archive| archive.extract(dir))
            .map_err(|e| e.to_string());
    }
    let zip = dir.with_extension("zip");
    fs::write(&zip, bytes).map_err(|e| e.to_string())?;
    let output = ssh::command("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(&zip)
        .arg(dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("ditto を起動できません: {e}"))?;
    install::outcome(&output).map(|_| ())
}

/// A release of Gasho.GPUI, downloaded and checked.
struct Release {
    version: String,
    archive: Archive,
    bytes: Vec<u8>,
    /// Whether the archive is the one of the app.
    app: bool,
}

/// A new app, unpacked beside where it goes and found whole.
struct Staged {
    /// The folder it is unpacked in, which goes away with this.
    folder: PathBuf,
    new: PathBuf,
    /// Where it goes.
    app: PathBuf,
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// Where Gasho.GPUI is on a computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gpui {
    /// The computer's name in the archives ([`this_platform`]).
    pub platform: &'static str,
    /// The folder of the program, when it is not in an app.
    pub dir: PathBuf,
    /// The folders its app can go in: the first that can be written has it. Only a Mac has any.
    pub applications: Vec<PathBuf>,
    /// The folder of the user's commands, which has `gasho-gpui`. Windows has none.
    pub bin: Option<PathBuf>,
}

impl Gpui {
    /// Where it is on this computer.
    pub fn here() -> Result<Self, String> {
        let platform = this_platform().ok_or_else(|| "この機器向けの Gasho.GPUI はありません".to_owned())?;
        Ok(Self {
            platform,
            dir: gpui_dir()?,
            applications: if cfg!(target_os = "macos") {
                vec![PathBuf::from("/Applications"), home()?.join("Applications")]
            } else {
                Vec::new()
            },
            bin: if cfg!(windows) {
                None
            } else {
                Some(home()?.join(".local").join("bin"))
            },
        })
    }

    /// Which of the folders of applications has its app. The user's own comes first: it went there because the
    /// computer's could not be written, and one there is not the installer's.
    fn applied(&self) -> Option<usize> {
        self.applications.iter().rposition(|folder| {
            let app = folder.join(GPUI_APP);
            program_in(&app).is_file() && info(&app, "CFBundleIdentifier").as_deref() == Some(GPUI_APP_ID)
        })
    }

    /// Its program, once it is in. The one that is not in an app comes first: an app that goes in takes it away, so it
    /// went in after the app.
    pub fn program(&self) -> Option<PathBuf> {
        let bare = self.dir.join(GPUI_PROGRAM);
        if bare.is_file() {
            return Some(bare);
        }
        Some(program_in(&self.applications[self.applied()?].join(GPUI_APP)))
    }

    /// Its version, once it is in: empty when nothing says it.
    pub fn version(&self) -> Option<String> {
        let program = self.program()?;
        let said = match app_of(&program) {
            Some(app) => info(app, "CFBundleShortVersionString"),
            None => fs::read_to_string(self.dir.join(GPUI_VERSION)).ok(),
        };
        Some(said.unwrap_or_default().trim().to_owned())
    }

    /// The latest release at `releases`: its app where one can go, else, when it has none or the server does not serve
    /// it yet, its program.
    fn fetch(&self, releases: &str) -> Result<Release, String> {
        let agent = agent();
        let manifest = manifest(&agent, &format!("{releases}/latest.json"))?;
        let folder = format!("{releases}/{}", manifest.version);
        if !self.applications.is_empty()
            && let Some(app) = manifest.platforms.get(&format!("{}-app", self.platform))
        {
            let url = format!("{folder}/{}", app.file);
            if let Some(bytes) = find(&agent, &url, app.size + 1)? {
                check(&bytes, app)?;
                return Ok(Release {
                    archive: app.clone(),
                    version: manifest.version,
                    bytes,
                    app: true,
                });
            }
        }
        let (archive, bytes) = archive(&agent, &manifest, self.platform, &folder)?;
        Ok(Release {
            version: manifest.version,
            archive,
            bytes,
            app: false,
        })
    }

    /// Unpacks the app of `release` beside where it goes, and sees that it is whole and that no one else's app is
    /// there. It goes where the one before is, else in the first of the folders that can be written.
    fn stage(&self, release: &Release) -> Result<Staged, String> {
        let mut folders: Vec<&PathBuf> = self.applications.iter().collect();
        if let Some(at) = self.applied() {
            folders[..=at].rotate_right(1);
        }
        let staged = folders
            .iter()
            .find_map(|applications| {
                let folder = applications.join(format!(".{GPUI_APP}.{}.new", std::process::id()));
                let _ = fs::remove_dir_all(&folder);
                let unpacked = folder.join("unpacked");
                fs::create_dir_all(&unpacked).ok()?;
                Some(Staged {
                    folder,
                    new: unpacked.join(GPUI_APP),
                    app: applications.join(GPUI_APP),
                })
            })
            .ok_or_else(|| {
                let folders: Vec<String> = folders.iter().map(|f| f.display().to_string()).collect();
                format!("{} に書けません", folders.join(" にも "))
            })?;
        if staged.app.symlink_metadata().is_ok()
            && info(&staged.app, "CFBundleIdentifier").as_deref() != Some(GPUI_APP_ID)
        {
            return Err(format!(
                "{} は Gasho.GPUI ではないので、置き換えませんでした",
                staged.app.display()
            ));
        }
        let file = &release.archive.file;
        unpack_app(&release.bytes, &staged.folder.join("unpacked"))
            .map_err(|why| format!("{file} を {} に展開できません: {why}", staged.folder.display()))?;
        if !runs(&program_in(&staged.new)) {
            return Err(format!("{file} の {GPUI_APP} に、動かせる {GPUI_PROGRAM} がありません"));
        }
        if info(&staged.new, "CFBundleIdentifier").as_deref() != Some(GPUI_APP_ID) {
            return Err(format!("{file} の {GPUI_APP} は Gasho.GPUI ではありません"));
        }
        Ok(staged)
    }

    /// Puts the app of `staged` in its place with its command, and then takes away the program that was not in an app.
    /// When it cannot, what was there comes back.
    fn put_app(&self, staged: Staged) -> Result<PathBuf, String> {
        let app = staged.app.clone();
        let program = program_in(&app);
        let before = staged.folder.join("before.app");
        let fail = |e: io::Error| format!("{} を置き換えられません: {e}", app.display());
        let replaces = app.symlink_metadata().is_ok();
        if replaces {
            fs::rename(&app, &before).map_err(fail)?;
        }
        let put = fs::rename(&staged.new, &app)
            .map_err(fail)
            .and_then(|()| self.link(&program));
        if let Err(why) = put {
            let _ = fs::rename(&app, &staged.new);
            if replaces && let Err(e) = fs::rename(&before, &app) {
                // It is not taken away with the folder.
                std::mem::forget(staged);
                return Err(format!(
                    "{why}。前のアプリは {} に残っています（戻せません: {e}）",
                    before.display()
                ));
            }
            return Err(why);
        }
        drop(staged);
        match fs::remove_dir_all(&self.dir) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                Err(format!("前の Gasho.GPUI（{}）を消せません: {e}", self.dir.display()))
            }
            _ => Ok(program),
        }
    }

    /// Puts the program of `release` in its folder, with its version.
    fn put_program(&self, release: &Release) -> Result<PathBuf, String> {
        let program = self.dir.join(GPUI_PROGRAM);
        unpack(&release.bytes, &release.archive.file, &self.dir)?;
        if !program.is_file() {
            return Err(format!("{} に {GPUI_PROGRAM} がありません", release.archive.file));
        }
        executable(&program)?;
        let said = self.dir.join(GPUI_VERSION);
        fs::write(&said, format!("{}\n", release.version))
            .map_err(|e| format!("{} を書けません: {e}", said.display()))?;
        Ok(program)
    }

    /// Makes `program` the command `gasho-gpui`.
    #[cfg(unix)]
    fn link(&self, program: &Path) -> Result<(), String> {
        match &self.bin {
            Some(bin) => link_command(program, bin, "gasho-gpui"),
            None => Ok(()),
        }
    }

    /// Windows has no folder of the user's commands; Gasho.GPUI's own gasho-gpui.exe is the one to run.
    #[cfg(not(unix))]
    fn link(&self, _program: &Path) -> Result<(), String> {
        Ok(())
    }

    /// Puts in the latest release at `releases`, with its command, and returns its program.
    pub fn install(&self, releases: &str) -> Result<PathBuf, String> {
        let release = self.fetch(releases)?;
        if release.app {
            return self.put_app(self.stage(&release)?);
        }
        let program = self.put_program(&release)?;
        self.link(&program)?;
        Ok(program)
    }

    /// Replaces it by the latest release at `releases`, unless it is replacing itself (it holds [`gpui_lock`]). With
    /// `reopen`, a Gasho.GPUI that runs is closed first and opened again after, whether the new version went in or not.
    /// Its registration (gpui.json) stays as it is, and so does its command, but on a Mac, where the program can move
    /// into the app.
    pub fn update(&self, releases: &str, reopen: bool) -> Result<Vec<String>, String> {
        let release = self.fetch(releases)?;
        let _held = hold(&gpui_lock(&self.dir), Duration::ZERO)?.ok_or_else(|| GPUI_UPDATING.to_owned())?;
        // Before it is closed: an app that is not whole closes nothing.
        let staged = if release.app { Some(self.stage(&release)?) } else { None };
        let reopen = reopen && running(GPUI_PROGRAM);
        if reopen {
            stop(GPUI_PROGRAM)?;
        }
        let replaced = match staged {
            Some(staged) => self.put_app(staged),
            None => self.put_program(&release).and_then(|program| {
                if !self.applications.is_empty() {
                    self.link(&program)?;
                }
                Ok(program)
            }),
        };
        let reopened = if reopen { self.open() } else { Ok(()) };
        replaced?;
        reopened?;
        Ok(Vec::new())
    }

    /// Opens it: an app by LaunchServices, as Finder does.
    fn open(&self) -> Result<(), String> {
        let program = self.program().ok_or_else(|| "Gasho.GPUI がありません".to_owned())?;
        let Some(app) = app_of(&program) else {
            return start(&program, &[]);
        };
        let output = ssh::command("/usr/bin/open")
            .arg("-a")
            .arg(app)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("open を起動できません: {e}"))?;
        install::outcome(&output)
            .map(|_| ())
            .map_err(|why| format!("{} を開けません: {why}", app.display()))
    }
}

/// Gasho.GPUI on this computer, registered with gasho-hub on `hub` (this computer when `None`) at `server`, as this
/// computer reaches it.
pub fn gpui(ssh: &Ssh, hub: Option<&str>, server: &str) -> Result<Vec<String>, String> {
    let _program = Gpui::here()?.install(GPUI)?;
    #[cfg(target_os = "linux")]
    desktop_entry(&_program)?;

    let code = install::pair_code(ssh, hub)?;
    let registration = pair(&agent(), server, &code)?;
    let path = state::gpui_path().map_err(|e| e.to_string())?;
    state::write_gpui(&path, &registration).map_err(|e| format!("{} を書けません: {e}", path.display()))?;
    Ok(Vec::new())
}

/// The version of Senju on this computer, a Windows one, once it is in: what `gasho-senju.exe version` says
/// (`gasho-senju 1.2.0`).
pub fn senju_windows_version() -> Option<String> {
    let program = windows_programs("gasho-senju").ok()?.join(SENJU_WINDOWS);
    if !program.is_file() {
        return None;
    }
    let output = ssh::command(&program)
        .arg("version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let said = String::from_utf8_lossy(&output.stdout);
    Some(said.split_whitespace().last().unwrap_or_default().to_owned())
}

/// Senju on this computer, a Windows one, registered with gasho-hub on `hub` (this computer when `None`), at `server`.
/// It starts at each logon from the user's `Run` key: a task of the Task Scheduler that runs at logon needs an
/// administrator, and Senju must not run as one.
pub fn senju_windows(ssh: &Ssh, hub: Option<&str>, server: &str) -> Result<Vec<String>, String> {
    let agent = agent();
    let (_, archive, bytes) = fetch(&agent, SENJU, "windows-x64")?;
    let dir = windows_programs("gasho-senju")?;
    unpack(&bytes, &archive.file, &dir)?;
    let program = dir.join(SENJU_WINDOWS);
    let code = install::pair_code(ssh, hub)?;
    let registered = ssh::command(&program)
        .args(["register", "--server", server, "--code", code.as_str()])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{} を起動できません: {e}", program.display()))?;
    install::outcome(&registered)?;
    let run = format!("\"{}\" run", program.display());
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let added = ssh::command("reg")
        .args([
            "add",
            key,
            "/v",
            "Gasho Senju",
            "/t",
            "REG_SZ",
            "/d",
            run.as_str(),
            "/f",
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("reg を起動できません: {e}"))?;
    install::outcome(&added).map_err(|why| format!("ログオンで始まるようにできません: {why}"))?;
    ssh::command(&program)
        .arg("run")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{} を始められません: {e}", program.display()))?;
    Ok(Vec::new())
}

/// The file Gasho.GPUI's updates hold a lock on while one replaces Gasho.GPUI in `dir`: the installer's
/// ([`Gpui::update`]), and Gasho.GPUI's own (4rtofl/Gasho.Epic#998). It is beside the folder, which an update replaces.
pub fn gpui_lock(dir: &Path) -> PathBuf {
    let mut name = dir.file_name().unwrap_or_default().to_owned();
    name.push(".lock");
    dir.with_file_name(name)
}

/// Why Gasho.GPUI is not replaced: it holds [`gpui_lock`].
pub const GPUI_UPDATING: &str = "Desktop アプリが自分で更新しているので、置き換えませんでした";

/// Holds the lock on `path`, as long as the file it returns is open; `None` when another still holds it after `wait`.
pub(crate) fn hold(path: &Path, wait: Duration) -> Result<Option<fs::File>, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{} をロックできません: {e}", path.display());
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| fail(&e))?;
    }
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|e| fail(&e))?;
    let asked = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(fs::TryLockError::WouldBlock) if asked.elapsed() < wait => thread::sleep(Duration::from_millis(200)),
            Err(fs::TryLockError::WouldBlock) => return Ok(None),
            Err(fs::TryLockError::Error(e)) => return Err(fail(&e)),
        }
    }
}

/// Whether a process of the program `name` runs for this user.
fn running(name: &str) -> bool {
    if cfg!(windows) {
        let filter = format!("IMAGENAME eq {name}");
        return ssh::command("tasklist")
            .args(["/FI", filter.as_str(), "/NH"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .is_ok_and(|out| {
                String::from_utf8_lossy(&out.stdout)
                    .to_ascii_lowercase()
                    .contains(&name.to_ascii_lowercase())
            });
    }
    ssh::command("sh")
        .args(["-c", r#"pgrep -U "$(id -u)" -x "$1" >/dev/null"#, "sh", name])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Closes the processes of the program `name` and waits for them to end: asked to first, then made to.
fn stop(name: &str) -> Result<(), String> {
    for force in [false, true] {
        let mut command = if cfg!(windows) {
            let mut command = ssh::command("taskkill");
            if force {
                command.arg("/F");
            }
            command.args(["/IM", name]);
            command
        } else {
            let mut command = ssh::command("sh");
            let signal = if force { "-KILL" } else { "-TERM" };
            command.args(["-c", r#"pkill "$2" -U "$(id -u)" -x "$1""#, "sh", name, signal]);
            command
        };
        let _ = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let asked = Instant::now();
        while asked.elapsed() < Duration::from_secs(10) {
            if !running(name) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(200));
        }
    }
    Err(format!("{name} を閉じられませんでした"))
}

/// A command for `program` on its own, to go on after the installer ends.
pub(crate) fn detached(program: &Path) -> Command {
    let mut command = ssh::command(program);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command
}

/// Starts `program` with `args` on its own.
fn start(program: &Path, args: &[&str]) -> Result<(), String> {
    detached(program)
        .args(args)
        .spawn()
        .map_err(|e| format!("{} を起動できません: {e}", program.display()))?;
    Ok(())
}

/// Gasho.GPUI's program in the folder `dir`, replaced by the latest release at `releases` as [`Gpui::update`] does where
/// it is not an app.
pub fn update_gpui(releases: &str, dir: &Path, reopen: bool) -> Result<Vec<String>, String> {
    let platform = this_platform().ok_or_else(|| "この機器向けの Gasho.GPUI はありません".to_owned())?;
    let gpui = Gpui {
        platform,
        dir: dir.to_owned(),
        applications: Vec::new(),
        bin: None,
    };
    gpui.update(releases, reopen)
}

/// Senju on this computer, a Windows one, replaced by the latest release at `releases`: the one that runs is closed
/// first, and started after with the registration it had (`%APPDATA%\gasho\senju.json`, outside its folder).
pub fn update_senju_windows(releases: &str) -> Result<Vec<String>, String> {
    let (_, archive, bytes) = fetch(&agent(), releases, "windows-x64")?;
    let dir = windows_programs("gasho-senju")?;
    if running(SENJU_WINDOWS) {
        stop(SENJU_WINDOWS)?;
    }
    let replaced = unpack(&bytes, &archive.file, &dir);
    let started = start(&dir.join(SENJU_WINDOWS), &["run"]);
    replaced?;
    started?;
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_archive_whose_size_or_sha256_is_not_the_manifests_is_refused() {
        let archive = Archive {
            file: "gasho-gpui-linux-x64.tar.gz".into(),
            // SHA-256 of "abc".
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
            size: 3,
        };
        assert_eq!(check(b"abc", &archive), Ok(()));
        assert!(check(b"abd", &archive).is_err());
        assert!(check(b"abcd", &archive).is_err());
    }

    #[test]
    fn a_program_in_the_app_is_opened_as_the_app() {
        let app = Path::new("/Applications").join(GPUI_APP);
        assert_eq!(app_of(&program_in(&app)), Some(app.as_path()));
        let bare = Path::new("/Users/me/.local/share/gasho/gpui").join(GPUI_PROGRAM);
        assert_eq!(app_of(&bare), None);
    }

    #[test]
    fn the_device_is_in_its_cookie() {
        let headers = [
            "other=1; Path=/",
            "gasho_device=d1.t1; Path=/; HttpOnly; SameSite=Strict",
        ];
        assert_eq!(device_cookie(headers), Some(("d1".into(), "t1".into())));
    }
}
