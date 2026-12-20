// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The steps 1 to 4: the stepper, the step's name and what it puts in, its rows (a card for Gasho.GPUI on 3), and
//! 「戻る」 and 「次へ」 (「完了」 on 4); 「サーバーを足す」 on 1. And what follows 「完了」.

use std::f32::consts::TAU;
use std::time::Duration;

use egpui::form::Input;
use egpui::{
    ActiveTheme, Badge, BadgeTone, BadgeVariant, Button, ButtonSize, ButtonVariant, Dialog, Icon, IconName, Stepper,
    Theme,
};
use gasho_installer::flow::{Action, Line, Row, RowId, Screen, Step, Tone};
use gasho_installer::release;
use gpui::{
    Animation, AnimationExt, AnyElement, ClickEvent, Context, Div, ElementId, FontWeight, div, img, prelude::*, px,
    radians, relative,
};

use super::Installer;
use crate::theme;

pub(super) fn render(installer: &Installer, step: Step, cx: &Context<Installer>) -> AnyElement {
    let theme = cx.theme().clone();
    let stepper = Stepper::new("steps")
        .steps(Step::ALL.map(|step| egpui::Step::new(step.label())))
        .current(step.index())
        .on_step_change(cx.listener(|this, index: &usize, _, cx| {
            this.go(Screen::Step(Step::ALL[*index]), cx);
        }));
    let heading = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .text_size(px(28.))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(relative(1.3))
        .child(name(step))
        .when(step == Step::Senju, |heading| {
            heading.child(
                Badge::new("senju-beta")
                    .variant(BadgeVariant::Outline)
                    .tone(BadgeTone::Neutral)
                    .text("Beta"),
            )
        });
    let main = div()
        .id("step")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .px(px(56.))
        .pt(px(24.))
        .pb(px(32.))
        .child(heading)
        .child(
            div()
                .mt(px(6.))
                .mb(px(24.))
                .max_w(px(900.))
                .text_color(theme.text_secondary)
                .children(description(step).iter().map(|line| div().child(*line))),
        )
        .when_some(installer.notice.clone(), |main, notice| {
            main.child(
                div()
                    .mb(px(16.))
                    .text_size(px(13.))
                    .text_color(theme::warning())
                    .child(notice),
            )
        })
        .child(match step {
            Step::Desktop => desktop(installer, &theme, cx),
            _ => machines(installer, step, &theme, cx),
        });
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_none()
                .pt(px(32.))
                .pb(px(8.))
                .px(px(16.))
                .flex()
                .justify_center()
                .child(div().w(px(720.)).max_w_full().child(stepper)),
        )
        .child(main)
        .child(footer(installer, step, &theme, cx))
        .child(add_dialog(installer, &theme, cx))
        .into_any_element()
}

/// The rows of 1, 2 and 4.
fn machines(installer: &Installer, step: Step, theme: &Theme, cx: &Context<Installer>) -> Div {
    let rows = installer.flow.rows(step);
    let empty = if !rows.is_empty() {
        None
    } else if installer.listing {
        Some("接続したことのある SSH の行き先を探しています")
    } else if step == Step::Daemon {
        Some("~/.ssh/config と known_hosts に、接続したことのあるサーバーがありません。＋ から足してください。")
    } else {
        Some("先に Daemon で、サーバーを足してください。")
    };
    let left_out = installer.flow.left_out(step);
    let list = div()
        .flex()
        .flex_col()
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .rounded(px(14.))
        .overflow_hidden()
        .children(
            rows.into_iter()
                .enumerate()
                .map(|(at, row)| machine_row(step, row, at == 0, theme, cx)),
        )
        .when_some(empty, |list, empty| {
            list.child(
                div()
                    .px(px(16.))
                    .py(px(20.))
                    .text_size(px(13.))
                    .text_color(theme.text_muted)
                    .child(empty),
            )
        });
    div()
        .child(
            div()
                .mb(px(10.))
                .min_h(px(32.))
                .flex()
                .items_center()
                .gap(px(10.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(if step == Step::Senju {
                    "機器"
                } else {
                    "サーバー"
                }))
                .when(step == Step::Daemon, |title| {
                    title.child(
                        Button::new("add-open")
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Icon)
                            .left_icon(Icon::new(IconName::Plus).size(px(16.)))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_add(cx))),
                    )
                }),
        )
        .child(list)
        .when(!left_out.is_empty(), |section| {
            section.child(
                div()
                    .mt(px(12.))
                    .text_size(px(13.))
                    .text_color(theme.text_muted)
                    .child(format!(
                        "{} は Windows なので、{} は入れられません。",
                        left_out.join("、"),
                        step.label()
                    )),
            )
        })
}

fn machine_row(step: Step, row: Row, first: bool, theme: &Theme, cx: &Context<Installer>) -> AnyElement {
    let icon = if row.here {
        IconName::PanelsTopLeft
    } else {
        IconName::Server
    };
    div()
        .flex()
        .items_center()
        .gap(px(14.))
        .px(px(16.))
        .py(px(12.))
        .min_h(px(64.))
        .when(!first, |item| item.border_t_1().border_color(theme.border))
        .child(
            div()
                .flex_none()
                .size(px(36.))
                .rounded(px(10.))
                .border_1()
                .border_color(theme.border)
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(icon).size(px(18.)).color(theme.text_secondary)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(row.name.clone()),
                        )
                        .when(!row.address.is_empty(), |name| {
                            name.child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(theme.font_mono.clone())
                                    .text_size(px(12.))
                                    .text_color(theme.text_secondary)
                                    .child(row.address.clone()),
                            )
                        }),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme.text_secondary)
                        .child(row.system.clone()),
                )
                .children(row.lines.iter().map(|line| note(line, theme))),
        )
        .child(
            div()
                .flex_none()
                .min_w(px(170.))
                .flex()
                .justify_end()
                .child(action(step, &row, false, theme, cx)),
        )
        .into_any_element()
}

/// 3: Gasho.GPUI, on this computer.
fn desktop(installer: &Installer, theme: &Theme, cx: &Context<Installer>) -> Div {
    let Some(row) = installer.flow.rows(Step::Desktop).into_iter().next() else {
        return div();
    };
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(40.))
        .child(
            img(installer.gpui_home.clone())
                .flex_none()
                .w(px(640.))
                .max_w_full()
                .rounded(px(12.))
                .border_1()
                .border_color(theme.border),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(220.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Gasho.GPUI"),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme.text_secondary)
                        .child(format!("このコンピューター · {}", row.system)),
                )
                .children(row.lines.iter().map(|line| note(line, theme)))
                .child(
                    div()
                        .mt(px(20.))
                        .flex()
                        .child(action(Step::Desktop, &row, true, theme, cx)),
                ),
        )
}

fn note(line: &Line, theme: &Theme) -> Div {
    let color = match line.tone {
        Tone::Muted => theme.text_muted,
        Tone::Success => theme::success(),
        Tone::Warning => theme::warning(),
        Tone::Error => theme.destructive,
    };
    div().text_size(px(13.)).text_color(color).child(line.text.clone())
}

fn key(row: RowId) -> ElementId {
    match row {
        RowId::Here => "row-here".into(),
        RowId::Machine(at) => ("row", at).into(),
    }
}

/// The turning mark of a row whose work goes on.
fn turning(row: RowId) -> ElementId {
    match row {
        RowId::Here => "turning-here".into(),
        RowId::Machine(at) => ("turning", at).into(),
    }
}

/// The right of a row: its button, or where its work stands. `main` is the one thing of its step (3), whose button
/// is the step's to press.
fn action(step: Step, row: &Row, main: bool, theme: &Theme, cx: &Context<Installer>) -> AnyElement {
    let id = row.id;
    let (variant, size, width) = if main {
        (ButtonVariant::Primary, ButtonSize::Md, 168.)
    } else {
        (ButtonVariant::Outline, ButtonSize::Sm, 132.)
    };
    let button = |label: &'static str, enabled: bool| {
        div()
            .min_w(px(width))
            .child(
                Button::new(key(id))
                    .label(label)
                    .variant(variant)
                    .size(size)
                    .full_width(true)
                    .disabled(!enabled)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.press(step, id, cx))),
            )
            .into_any_element()
    };
    let state = |label: &'static str| {
        div()
            .min_w(px(width))
            .h(px(if main { 40. } else { 32. }))
            .px(px(14.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .bg(theme.surface_raised)
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.text_secondary)
            .child(
                Icon::new(IconName::LoaderCircle)
                    .size(px(14.))
                    .color(theme.text_primary)
                    .with_animation(
                        turning(id),
                        Animation::new(Duration::from_millis(900)).repeat(),
                        |icon, t| icon.rotate(radians(t * TAU)),
                    ),
            )
            .child(label)
            .into_any_element()
    };
    match &row.action {
        Action::Connect => button("接続する", true),
        Action::Install => button("インストール", true),
        Action::Retry => button("もう一度", true),
        Action::Locked => button("インストール", false),
        Action::Connecting => state("接続中"),
        Action::Installing => state("インストール中"),
        Action::Installed => div()
            .min_w(px(width))
            .h(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::success())
            .child(Icon::new(IconName::CircleCheck).size(px(16.)).color(theme::success()))
            .child("インストール済み")
            .into_any_element(),
        Action::Unavailable(why) => div()
            .text_size(px(13.))
            .text_color(theme.text_muted)
            .whitespace_nowrap()
            .child(why.clone())
            .into_any_element(),
    }
}

fn footer(installer: &Installer, step: Step, theme: &Theme, cx: &Context<Installer>) -> Div {
    div()
        .flex_none()
        .h(px(68.))
        .px(px(56.))
        .border_t_1()
        .border_color(theme.border)
        .flex()
        .items_center()
        .gap(px(16.))
        .child(
            Button::new("back")
                .label("戻る")
                .variant(ButtonVariant::Ghost)
                .left_icon(Icon::new(IconName::ArrowLeft).size(px(16.)).color(theme.text_secondary))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.back(step, cx))),
        )
        .child(div().flex_1())
        .child(
            Button::new("next")
                .label(if step.next().is_some() { "次へ" } else { "完了" })
                .disabled(!installer.flow.ready(step))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.next(step, cx))),
        )
}

/// 「サーバーを足す」: drawn on every step, as egpui's dialog asks, and opened from the 「＋」 of 1.
fn add_dialog(installer: &Installer, theme: &Theme, cx: &Context<Installer>) -> Dialog {
    let add = &installer.add;
    Dialog::new("add")
        .open(add.open)
        .on_open_change(cx.listener(|this, open: &bool, _, cx| {
            if !*open {
                this.close_add(cx);
            }
        }))
        .w(px(480.))
        .p(px(24.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .bg(theme.surface_raised)
        .border_1()
        .border_color(theme.border)
        .rounded(px(16.))
        .child(
            div()
                .text_size(px(17.))
                .font_weight(FontWeight::SEMIBOLD)
                .child("サーバーを足す"),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .child("SSH の行き先"),
                )
                .child(Input::new(&add.input).error(add.error.is_some())),
        )
        .when_some(add.error.clone(), |dialog, error| {
            dialog.child(div().text_size(px(13.)).text_color(theme::warning()).child(error))
        })
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.text_secondary)
                .child("足せるのは、この機器から一度 SSH で接続したことのあるサーバーだけです。"),
        )
        .child(
            div()
                .mt(px(4.))
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    Button::new("add-cancel")
                        .label("やめる")
                        .variant(ButtonVariant::Ghost)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_add(cx))),
                )
                .child(
                    Button::new("add-submit")
                        .label("足す")
                        .loading(add.checking)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.submit_add(cx))),
                ),
        )
}

/// What follows 「完了」, and what a run after it opens on: a stand-in until the dashboard
/// (4rtofl/Gasho.Epic#1119) takes its place.
pub(super) fn done(installer: &Installer, cx: &Context<Installer>) -> AnyElement {
    let theme = cx.theme().clone();
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .px(px(56.))
        .child(super::logo(120., 0.))
        .child(
            div()
                .mt(px(12.))
                .text_size(px(28.))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Gasho は入っています"),
        )
        .child(
            div()
                .text_color(theme.text_secondary)
                .child("このコンピューターの Gasho.GPUI か、ブラウザで Gasho サーバーを開いて使います。"),
        )
        .when(release::gpui_program().is_some(), |done| {
            done.child(
                div().mt(px(12.)).child(
                    Button::new("open-gpui")
                        .label("Gasho を開く")
                        .size(ButtonSize::Lg)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_gpui(cx))),
                ),
            )
        })
        .when_some(installer.notice.clone(), |done, notice| {
            done.child(div().text_size(px(13.)).text_color(theme::warning()).child(notice))
        })
        .into_any_element()
}

fn name(step: Step) -> &'static str {
    match step {
        Step::Desktop => "Desktop アプリ",
        step => step.label(),
    }
}

fn description(step: Step) -> &'static [&'static str] {
    match step {
        Step::Daemon => &[
            "Daemon は Coding Agent を制御する常駐アプリケーションです。Claude Code などの Coding Agent が実際に動作する機器を選択してください。",
        ],
        Step::Hub => &[
            "Hub は、各サーバーの Daemon をまとめ、GPUI やスマートフォンからの接続を受けるサーバーアプリケーションです。Hub を入れるサーバーを 1 台選択してください。Hub は 1 台にだけ入れられます。",
        ],
        Step::Desktop => &[
            "Gasho は、GPUI で構築された軽量なマルチプラットフォームネイティブアプリケーションです。",
            "Windows / Mac / Linux / iOS / Android に対応しており、プラットフォーム間で変わらない操作性を実現しています。",
        ],
        Step::Senju => &[
            "Senju は、画面のある機器に常駐し、Coding Agent の求めに応じて画面を撮り、マウスとキーボードの入力を送るアプリケーションです。Coding Agent に画面を操作させる機器を選択してください。入れずに完了することもできます。",
        ],
    }
}
