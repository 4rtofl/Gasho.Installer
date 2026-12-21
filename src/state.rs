// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! What the installer keeps between runs (`installer.json`): whether the first run is done, and the machines of the
//! dashboard. Also the registration it writes into Gasho.GPUI's
//! `gpui.json`. Both are in the folder `gasho` of the user's settings, as Gasho.GPUI's `config::resolve_path` puts
//! gpui.json.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Names installer.json in place of the folder of the user's settings.
pub const PATH_VAR: &str = "GASHO_INSTALLER_CONFIG";
/// Gasho.GPUI's `config::PATH_VAR`.
pub const GPUI_PATH_VAR: &str = "GASHO_GPUI_CONFIG";

/// installer.json.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    /// 「完了」 of step 4 was pressed: a run after it opens on the dashboard.
    #[serde(default)]
    pub first_run_done: bool,
    /// The machines of the dashboard, as ssh is given them: those the first run reached and those 「マシンを足す」
    /// added. A file of an installer before the dashboard has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub machines: Vec<String>,
    /// The machine gasho-hub is on, of [`Saved::machines`]: the one registrations get their codes from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hub: Option<String>,
    /// What a later installer wrote, kept as it is.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// The folder `gasho` of the user's settings on `os` (`std::env::consts::OS`), with `var` reading the environment.
fn settings_dir(os: &str, var: &impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let var = |name: &str| var(name).filter(|v| !v.is_empty());
    let dir = match os {
        "windows" => PathBuf::from(var("APPDATA")?),
        "macos" => PathBuf::from(var("HOME")?).join("Library").join("Application Support"),
        _ => match var("XDG_CONFIG_HOME") {
            Some(dir) => dir.into(),
            None => PathBuf::from(var("HOME")?).join(".config"),
        },
    };
    Some(dir.join("gasho"))
}

fn resolve(os: &str, var: impl Fn(&str) -> Option<OsString>, path_var: &str, file: &str) -> Option<PathBuf> {
    if let Some(path) = var(path_var).filter(|v| !v.is_empty()) {
        return Some(path.into());
    }
    Some(settings_dir(os, &var)?.join(file))
}

/// installer.json on `os`: `GASHO_INSTALLER_CONFIG`, else beside gpui.json. `None` when the variables it needs are
/// missing.
pub fn resolve_path(os: &str, var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    resolve(os, var, PATH_VAR, "installer.json")
}

/// gpui.json on `os`, where Gasho.GPUI reads it.
pub fn resolve_gpui_path(os: &str, var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    resolve(os, var, GPUI_PATH_VAR, "gpui.json")
}

fn found(resolved: Option<PathBuf>, path_var: &str) -> io::Result<PathBuf> {
    resolved.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("設定ファイルの場所が決められません（{path_var} を設定してください）"),
        )
    })
}

/// installer.json on this computer.
pub fn path() -> io::Result<PathBuf> {
    found(
        resolve_path(std::env::consts::OS, |name| std::env::var_os(name)),
        PATH_VAR,
    )
}

/// gpui.json on this computer.
pub fn gpui_path() -> io::Result<PathBuf> {
    found(
        resolve_gpui_path(std::env::consts::OS, |name| std::env::var_os(name)),
        GPUI_PATH_VAR,
    )
}

/// What installer.json holds: nothing yet ([`Saved::default`]) when there is no file.
pub fn load(path: &Path) -> io::Result<Saved> {
    match fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Saved::default()),
        Err(e) => Err(e),
    }
}

pub fn save(path: &Path, saved: &Saved) -> io::Result<()> {
    let mut json = serde_json::to_vec_pretty(saved)?;
    json.push(b'\n');
    write(path, &json, false)
}

/// Keeps that 「完了」 was pressed, with the machines the first run reached and the one gasho-hub went on. A file that
/// cannot be read is written again.
pub fn finish(path: &Path, machines: Vec<String>, hub: Option<String>) -> io::Result<()> {
    change(path, |saved| {
        saved.first_run_done = true;
        saved.machines = machines;
        saved.hub = hub;
    })
}

/// Keeps the dashboard's machines and the one gasho-hub is on.
pub fn keep(path: &Path, machines: Vec<String>, hub: Option<String>) -> io::Result<()> {
    change(path, |saved| {
        saved.machines = machines;
        saved.hub = hub;
    })
}

fn change(path: &Path, edit: impl FnOnce(&mut Saved)) -> io::Result<()> {
    let mut saved = load(path).unwrap_or_default();
    edit(&mut saved);
    save(path, &saved)
}

/// This computer's registration with gasho-hub, as Gasho.GPUI's `Config` keeps it (`server` and its `Device`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registration {
    /// gasho-hub's base URL, such as `http://studio.lan:7742`.
    pub server: String,
    pub device_id: String,
    pub token: String,
    /// The name gasho-hub gave the device.
    pub name: String,
}

/// gpui.json with `registration` in it, from the text it had (`None`: no file). Its other settings stay; a text that
/// is not a JSON object is not Gasho.GPUI's, which cannot read it either, and is replaced.
pub fn gpui_config(before: Option<&[u8]>, registration: &Registration) -> Vec<u8> {
    let mut config = before
        .and_then(|bytes| serde_json::from_slice::<Map<String, Value>>(bytes).ok())
        .unwrap_or_default();
    for (key, value) in [
        ("server", &registration.server),
        ("deviceId", &registration.device_id),
        ("token", &registration.token),
        ("name", &registration.name),
    ] {
        config.insert(key.to_owned(), Value::String(value.clone()));
    }
    let mut json = serde_json::to_vec_pretty(&config).unwrap_or_default();
    json.push(b'\n');
    json
}

/// Writes `registration` into gpui.json at `path`, readable by the user alone on Unix as Gasho.GPUI writes it: the
/// token lets anyone holding it act as this device.
pub fn write_gpui(path: &Path, registration: &Registration) -> io::Result<()> {
    let before = match fs::read(path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    write(path, &gpui_config(before.as_deref(), registration), true)
}

/// Writes `bytes` at `path` through a file beside it, so that a reader finds the old text or the new, never a part.
fn write(path: &Path, bytes: &[u8], private: bool) -> io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        // Only the folders it creates: one that is there already belongs to others too.
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(dir)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = path.with_file_name(name);
    let written = fs::File::create(&temporary)
        .and_then(|mut file| {
            #[cfg(unix)]
            if private {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(fs::Permissions::from_mode(0o600))?;
            }
            #[cfg(not(unix))]
            let _ = private;
            io::Write::write_all(&mut file, bytes)
        })
        .and_then(|()| fs::rename(&temporary, path));
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}
