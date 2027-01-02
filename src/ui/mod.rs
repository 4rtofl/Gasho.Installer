// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The window: how Gasho Canary goes in ([`guide`]), or, where the installer was used before its last version, the
//! dashboard ([`dashboard`]), drawn from the library's [`Dashboard`]. The work a press starts runs on the background
//! executor's threads, one job each, and its end goes back to the dashboard.
//!
//! The window does none of that work itself: what is fetched, checked and unpacked is the library's to do, where the
//! tests see it. An archive unpacked here would go around the check against its manifest
//! ([`gasho_installer::release`]).

mod dashboard;
mod guide;

use std::path::PathBuf;

use egpui::{ActiveTheme, TextInput, TextInputEvent};
use gasho_installer::dashboard::{self as table, Column, Dashboard};
use gasho_installer::flow::{RowId, Screen};
use gasho_installer::hosts::{self, AddError, Destination};
use gasho_installer::install;
use gasho_installer::ssh::Ssh;
use gasho_installer::system::{Os, System};
use gasho_installer::{state, terminal};
use gpui::{Context, Div, Entity, FocusHandle, Render, Window, div, prelude::*, px, relative};

/// Gasho's logo, as Gasho.GPUI's sidebar has it.
const HANDS: &str = "\u{1F64F}";
/// The size of the logo's glyph, as a part of the logo's box: an emoji font draws a little inside its em.
const GLYPH: f32 = 0.86;

pub struct Installer {
    focus: FocusHandle,
    screen: Screen,
    /// This computer's.
    os: Os,
    dashboard: Dashboard,
    ssh: Ssh,
    /// The file that keeps whether the first run is done and the dashboard's machines, when its place is known.
    saved: Option<PathBuf>,
    /// The dashboard's machines and the one gasho-hub is on, as the file has them.
    kept: (Vec<String>, Option<String>),
    /// What went wrong that no row shows.
    notice: Option<String>,
    add: Add,
}

/// 「マシンを足す」 of the dashboard.
struct Add {
    open: bool,
    input: Entity<TextInput>,
    error: Option<String>,
    /// Whether ssh is reading what was typed.
    checking: bool,
}

impl Installer {
    /// `not_updated`: why the installer's own update put this version back, when it did.
    pub fn new(not_updated: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // egpui's root takes the keys while no component has the focus.
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let input = cx.new(|cx| TextInput::new(window, cx).placeholder("user@host か、~/.ssh/config の Host"));
        cx.subscribe_in(&input, window, |this, _, event, _, cx| match event {
            TextInputEvent::Enter => this.submit_add(cx),
            TextInputEvent::Escape => this.close_add(cx),
            TextInputEvent::Change if this.add.error.take().is_some() => cx.notify(),
            _ => {}
        })
        .detach();
        // Someone who logged in to Claude Code at the terminal 「ログインする」 opened comes back to the window.
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                for job in this.dashboard.read_logging_in() {
                    this.run(job, cx);
                }
            }
        })
        .detach();

        let (saved, loaded, notice) = match state::path() {
            Ok(path) => match state::load(&path) {
                Ok(loaded) => (Some(path), loaded, None),
                Err(e) => {
                    let notice = format!("{} を読めません: {e}", path.display());
                    (Some(path), state::Saved::default(), Some(notice))
                }
            },
            Err(e) => (
                None,
                state::Saved::default(),
                Some(format!("インストーラーの設定の置き場が分かりません: {e}")),
            ),
        };
        let here = System::here();
        let mut installer = Installer {
            focus,
            screen: Screen::first(&loaded),
            os: here.os.clone(),
            dashboard: Dashboard::new(here, loaded.hub.clone()),
            ssh: Ssh::default(),
            saved,
            kept: (loaded.machines.clone(), loaded.hub.clone()),
            notice: not_updated.or(notice),
            add: Add {
                open: false,
                input,
                error: None,
                checking: false,
            },
        };
        if installer.screen == Screen::Dashboard {
            installer.open_dashboard(loaded.machines, cx);
        }
        installer
    }

    /// Fills the dashboard with this computer and `machines`, and reads each. Where each name connects is ssh's to say
    /// (`ssh -G`), off the window's thread. No row is read before all of `machines` are in the table: the end of a read
    /// keeps the table's machines in installer.json ([`Installer::keep`]), which would write them as none.
    fn open_dashboard(&mut self, machines: Vec<String>, cx: &mut Context<Self>) {
        let ssh = self.ssh.clone();
        let work = cx.background_executor().spawn(async move {
            machines
                .iter()
                .map(|name| hosts::destination(&ssh, name))
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let destinations = work.await;
            this.update(cx, |this, cx| {
                for destination in destinations {
                    this.dashboard.add(destination);
                }
                for job in this.dashboard.read_all() {
                    this.run(job, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn run_some(&mut self, job: Option<table::Job>, cx: &mut Context<Self>) {
        if let Some(job) = job {
            self.run(job, cx);
        }
    }

    /// Runs a job of the dashboard, and the jobs its end starts.
    fn run(&mut self, job: table::Job, cx: &mut Context<Self>) {
        let ssh = self.ssh.clone();
        let running = job.clone();
        let work = cx
            .background_executor()
            .spawn(async move { install::run_dashboard(&ssh, &running) });
        cx.spawn(async move |this, cx| {
            let ended = work.await;
            this.update(cx, |this, cx| {
                for next in this.dashboard.finished(&job, ended) {
                    this.run(next, cx);
                }
                // A machine read with gasho-hub on it is the one to keep, when none was kept.
                this.keep();
                // The installer's new version goes in once this one ends, and opens.
                if this.dashboard.replaced() {
                    cx.quit();
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Keeps the dashboard's machines and the one gasho-hub is on, when they changed.
    fn keep(&mut self) {
        let machines = self.dashboard.names();
        let hub = self.dashboard.hub().and_then(|hub| hub.name().map(str::to_owned));
        if self.kept == (machines.clone(), hub.clone()) {
            return;
        }
        if let Some(path) = &self.saved
            && let Err(e) = state::keep(path, machines.clone(), hub.clone())
        {
            self.notice = Some(format!("{} に書けませんでした: {e}", path.display()));
        }
        self.kept = (machines, hub);
    }

    /// A cell's button: 「インストール」, or 「ログインする」, which opens a terminal.
    fn press_cell(&mut self, row: RowId, column: Column, cx: &mut Context<Self>) {
        if let Some((destination, claude)) = self.dashboard.login(row) {
            if let Err(e) = terminal::login(&self.ssh, destination.as_deref(), &claude) {
                self.notice = Some(e);
            }
            cx.notify();
            return;
        }
        let job = self.dashboard.press(row, column);
        self.run_some(job, cx);
    }

    /// 「更新を調べる」.
    fn check_updates(&mut self, cx: &mut Context<Self>) {
        let job = self.dashboard.check();
        self.run_some(job, cx);
    }

    /// 「更新する」 of the installer itself.
    fn update_installer(&mut self, cx: &mut Context<Self>) {
        let job = self.dashboard.update_installer();
        self.run_some(job, cx);
    }

    /// 「n つを更新する」: one update at a time, each started as the one before ends.
    fn update_all(&mut self, cx: &mut Context<Self>) {
        let job = self.dashboard.update_all();
        self.run_some(job, cx);
    }

    /// 「閉じる」 of what is above the table.
    fn close_band(&mut self, cx: &mut Context<Self>) {
        self.dashboard.close_band();
        cx.notify();
    }

    fn open_add(&mut self, cx: &mut Context<Self>) {
        self.add.open = true;
        self.add.error = None;
        self.add.input.update(cx, |input, cx| input.clear(cx));
        cx.notify();
    }

    fn close_add(&mut self, cx: &mut Context<Self>) {
        self.add.open = false;
        cx.notify();
    }

    /// 「足す」: what was typed, if ssh has connected to it before.
    fn submit_add(&mut self, cx: &mut Context<Self>) {
        if self.add.checking {
            return;
        }
        let typed = self.add.input.read(cx).value().to_owned();
        let ssh = self.ssh.clone();
        self.add.checking = true;
        self.add.error = None;
        let work = cx
            .background_executor()
            .spawn(async move { hosts::check_destination(&ssh, &typed) });
        cx.spawn(async move |this, cx| {
            let checked = work.await;
            this.update(cx, |this, cx| this.checked(checked, cx)).ok();
        })
        .detach();
        cx.notify();
    }

    fn checked(&mut self, checked: Result<Destination, AddError>, cx: &mut Context<Self>) {
        self.add.checking = false;
        match checked {
            Ok(destination) => {
                let row = self.dashboard.add(destination);
                self.keep();
                self.add.open = false;
                let job = self.dashboard.read(row);
                self.run_some(job, cx);
            }
            Err(AddError::Empty) => {}
            Err(error) => self.add.error = Some(table::add_error(&error)),
        }
        cx.notify();
    }
}

/// Gasho's logo, `size` px square, each hand `apart` px out from its place: the platform's emoji font draws it, cut
/// down its middle into the two hands.
fn logo(size: f32, apart: f32) -> Div {
    let half = size / 2.;
    let hand = |left: f32, glyph_left: f32| {
        div()
            .absolute()
            .top_0()
            .left(px(left))
            .w(px(half))
            .h(px(size))
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left(px(glyph_left))
                    .w(px(size))
                    .h(px(size))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(size * GLYPH))
                    .line_height(px(size))
                    .child(HANDS),
            )
    };
    div()
        .relative()
        .w(px(size))
        .h(px(size))
        .child(hand(-apart, 0.))
        .child(hand(half + apart, -half))
}

impl Render for Installer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let page = match self.screen {
            Screen::Guide => guide::render(self, cx),
            Screen::Dashboard => dashboard::render(self, cx),
        };
        // The font and the line height egpui's components inherit, as a browser's page gives EasyUI's.
        let root = div()
            .size_full()
            .relative()
            .bg(theme.bg)
            .text_color(theme.text_primary)
            .font_family(theme.font_sans.clone())
            .text_size(px(14.))
            .line_height(relative(1.5))
            .child(page);
        egpui::focus::root(root, &self.focus, cx)
    }
}
