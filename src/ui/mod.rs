// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The window: the title (0, [`title`]), the steps 1 to 4 and what follows 「完了」 ([`steps`]), drawn from the
//! library's [`Flow`]. The work a press starts runs on the background executor's threads, one job each, and its end
//! goes back to the flow.

mod steps;
mod title;

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;

use egpui::{ActiveTheme, TextInput, TextInputEvent};
use gasho_installer::flow::{Action, Flow, Job, RowId, Screen, Step};
use gasho_installer::hosts::{self, AddError, Destination};
use gasho_installer::install::{self, Ended};
use gasho_installer::ssh::{self, Ssh};
use gasho_installer::system::System;
use gasho_installer::{release, state};
use gpui::{Context, Div, Entity, FocusHandle, Image, ImageFormat, Render, Window, div, prelude::*, px, relative};

/// Gasho.GPUI's home, with a sample session: what step 3 shows.
const GPUI_HOME: &[u8] = include_bytes!("../assets/gpui-home.png");
/// Gasho's logo, as Gasho.GPUI's sidebar has it.
const HANDS: &str = "\u{1F64F}";
/// The size of the logo's glyph, as a part of the logo's box: an emoji font draws a little inside its em.
const GLYPH: f32 = 0.86;

pub struct Installer {
    focus: FocusHandle,
    screen: Screen,
    flow: Flow,
    ssh: Ssh,
    /// The file that keeps whether the first run is done, when its place is known.
    saved: Option<PathBuf>,
    /// What went wrong that no row shows.
    notice: Option<String>,
    /// Whether the SSH destinations are still being read.
    listing: bool,
    add: Add,
    /// The title's animation plays from its start each time this changes.
    title_play: usize,
    gpui_home: Arc<Image>,
}

/// 「サーバーを足す」.
struct Add {
    open: bool,
    input: Entity<TextInput>,
    error: Option<String>,
    /// Whether ssh is reading what was typed.
    checking: bool,
}

impl Installer {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // egpui's root takes the keys while no component has the focus.
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let input = cx.new(|cx| TextInput::new(window, cx).placeholder("user@host か、~/.ssh/config の Host"));
        cx.subscribe_in(&input, window, |this, _, event, _, cx| match event {
            TextInputEvent::Enter => this.submit_add(cx),
            TextInputEvent::Escape => this.close_add(cx),
            TextInputEvent::Change => {
                if this.add.error.take().is_some() {
                    cx.notify();
                }
            }
            _ => {}
        })
        .detach();

        let (saved, screen, notice) = match state::path() {
            Ok(path) => match state::load(&path) {
                Ok(loaded) => (Some(path), Screen::first(&loaded), None),
                Err(e) => {
                    let notice = format!("{} を読めません: {e}", path.display());
                    (Some(path), Screen::Title, Some(notice))
                }
            },
            Err(e) => (
                None,
                Screen::Title,
                Some(format!("インストーラーの設定の置き場が分かりません: {e}")),
            ),
        };
        let mut installer = Installer {
            focus,
            screen,
            flow: Flow::new(System::here()),
            ssh: Ssh::default(),
            saved,
            notice,
            listing: true,
            add: Add {
                open: false,
                input,
                error: None,
                checking: false,
            },
            title_play: 0,
            gpui_home: Arc::new(Image::from_bytes(ImageFormat::Png, GPUI_HOME.to_vec())),
        };
        installer.list(cx);
        installer
    }

    /// Reads the destinations of `~/.ssh/config` and known_hosts that ssh has connected to.
    fn list(&mut self, cx: &mut Context<Self>) {
        let ssh = self.ssh.clone();
        let work = cx.background_executor().spawn(async move {
            match hosts::home() {
                Some(home) => hosts::list(&ssh, &home),
                None => Vec::new(),
            }
        });
        cx.spawn(async move |this, cx| {
            let found = work.await;
            this.update(cx, |this, cx| {
                this.listing = false;
                for destination in found {
                    this.flow.add(destination);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Runs `job`, and the jobs its end starts.
    fn start(&mut self, job: Option<Job>, cx: &mut Context<Self>) {
        let Some(job) = job else {
            return;
        };
        let ssh = self.ssh.clone();
        let running = job.clone();
        let work = cx
            .background_executor()
            .spawn(async move { install::run(&ssh, &running) });
        cx.spawn(async move |this, cx| {
            let ended = work.await;
            this.update(cx, |this, cx| this.ended(&job, ended, cx)).ok();
        })
        .detach();
        cx.notify();
    }

    fn ended(&mut self, job: &Job, ended: Ended, cx: &mut Context<Self>) {
        match (job, ended) {
            (Job::Probe { machine, .. }, Ended::Probed(result)) => self.flow.probed(*machine, result),
            (_, Ended::Finished(result)) => {
                for next in self.flow.finished(job, result) {
                    self.start(Some(next), cx);
                }
            }
            (_, Ended::Probed(_)) => {}
        }
        cx.notify();
    }

    /// The button of a row of `step`.
    fn press(&mut self, step: Step, row: RowId, cx: &mut Context<Self>) {
        let action = self.flow.rows(step).into_iter().find(|r| r.id == row).map(|r| r.action);
        let job = match (action, row) {
            (Some(Action::Connect), RowId::Machine(machine)) => self.flow.connect(machine),
            _ => self.flow.install(step, row),
        };
        self.start(job, cx);
    }

    fn go(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.screen = screen;
        cx.notify();
    }

    fn back(&mut self, step: Step, cx: &mut Context<Self>) {
        self.go(step.previous().map_or(Screen::Title, Screen::Step), cx);
    }

    /// 「次へ」, and 「完了」 on step 4, which keeps that the first run is done.
    fn next(&mut self, step: Step, cx: &mut Context<Self>) {
        if !self.flow.ready(step) {
            return;
        }
        match step.next() {
            Some(next) => self.go(Screen::Step(next), cx),
            None => {
                if let Some(path) = &self.saved
                    && let Err(e) = state::finish(path)
                {
                    self.notice = Some(format!("{} に書けませんでした: {e}", path.display()));
                }
                self.go(Screen::Done, cx);
            }
        }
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
                self.flow.add(destination);
                self.add.open = false;
            }
            Err(AddError::Empty) => {}
            Err(error) => self.add.error = Some(error.to_string()),
        }
        cx.notify();
    }

    /// 「Gasho を開く」.
    fn open_gpui(&mut self, cx: &mut Context<Self>) {
        let Some(program) = release::gpui_program() else {
            return;
        };
        let started = ssh::command(&program)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if let Err(e) = started {
            self.notice = Some(format!("{} を起動できません: {e}", program.display()));
            cx.notify();
        }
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let page = match self.screen {
            Screen::Title => title::render(self, window, cx),
            Screen::Step(step) => steps::render(self, step, cx),
            Screen::Done => steps::done(self, cx),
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
