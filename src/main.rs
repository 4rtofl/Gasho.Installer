// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! Gasho's installer: one window ([`ui`]), drawn with egpui's components in Gasho.GPUI's colors ([`theme`]), over
//! the library's first run (`gasho_installer`).
//!
//!   gasho-installer              opens the window
//!   gasho-installer --version    prints `gasho-installer <version>` (scripts/native.ts checks a build by it)
//!
//! The installer's own update starts it with `--replace`, `--updated` and `--not-updated`
//! ([`gasho_installer::self_update`]).
//!
//! With `GASHO_INSTALLER_QUIT_WHEN_OPEN=1`, the app quits once the platform has drawn the window, printing
//! [`OPENED`]: how CI checks that a release's program, unpacked as a person would, opens its window (scripts/open.ts).

// A release build for Windows opens no console beside its window; `cargo run` keeps one, for what the app prints.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod theme;
mod ui;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use gasho_installer::self_update;
use gpui::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};

const TITLE: &str = "Gasho インストーラー";
/// What the app prints once the platform has drawn the window, with `GASHO_INSTALLER_QUIT_WHEN_OPEN=1`: scripts/open.ts
/// waits for these words.
const OPENED: &str = "gasho-installer: the window opened";

fn main() {
    let mut args = std::env::args_os().skip(1);
    let asked = args.next();
    // The folder of the update that put this version in, and why one did not put a newer one in.
    let mut updated = None;
    let mut not_updated = None;
    match asked.as_deref().and_then(OsStr::to_str) {
        Some("--version") => {
            println!("gasho-installer {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some(self_update::REPLACE) => {
            let (Some(installed), Some(version)) = (args.next(), args.next()) else {
                eprintln!("usage: gasho-installer {} <installed> <version>", self_update::REPLACE);
                std::process::exit(2);
            };
            if let Err(why) = self_update::run(Path::new(&installed), &version.to_string_lossy()) {
                eprintln!("gasho-installer: {why}");
                std::process::exit(1);
            }
            return;
        }
        Some(self_update::UPDATED) => updated = args.next().map(PathBuf::from),
        Some(self_update::NOT_UPDATED) => not_updated = args.next().map(|why| why.to_string_lossy().into_owned()),
        _ => {}
    }
    let after_update = updated.is_some() || not_updated.is_some();
    let settle = move || self_update::settle(updated.as_deref(), after_update);
    let quit_when_open = std::env::var("GASHO_INSTALLER_QUIT_WHEN_OPEN").as_deref() == Ok("1");

    gpui_platform::application()
        .with_assets(egpui::Assets)
        .run(move |cx: &mut App| {
            // Without DISPLAY and WAYLAND_DISPLAY, gpui on Linux runs headless, where a window "opens" on no screen.
            if quit_when_open && cx.compositor_name() == "headless" {
                eprintln!("gasho-installer: no display to open the window on (DISPLAY and WAYLAND_DISPLAY name none)");
                std::process::exit(1);
            }
            theme::set(cx);
            let settle_before_quit = settle.clone();
            let bounds = Bounds::centered(None, size(px(1080.), px(720.)), cx);
            let opening = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(640.), px(480.))),
                    app_id: Some("gasho-installer".into()),
                    titlebar: Some(TitlebarOptions {
                        title: Some(TITLE.into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                move |window, cx| {
                    // gpui's Wayland window leaves the titlebar's title out of its xdg_toplevel: set here, it gets it.
                    window.set_window_title(TITLE);
                    if quit_when_open {
                        // The platform asks for a frame once the window is on the screen, and the second ask comes
                        // after the first frame was presented.
                        window.on_next_frame(move |window, _| {
                            window.on_next_frame(move |_, cx| {
                                settle_before_quit();
                                println!("{OPENED}");
                                cx.quit();
                            });
                        });
                    }
                    cx.new(|cx| ui::Installer::new(not_updated, window, cx))
                },
            );
            cx.spawn(async move |cx| {
                opening.await.expect("open the window");
                cx.update(|cx| cx.activate(true));
                // Once only: a second one, still waiting for the lock, would remove the folder of a next update.
                if !quit_when_open {
                    // It may wait for the one that replaced this installer to end, so not on the window's thread.
                    cx.background_executor().spawn(async move { settle() }).await;
                }
            })
            .detach();
        });
}
