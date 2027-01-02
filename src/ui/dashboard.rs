// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The dashboard: the band at the top (the installer's version, its channel, its new release with 「更新する」 or
//! 「開く」, and 「更新を調べる」), that no version comes after this one ([`gasho_installer::canary`]), what the latest
//! releases are (「<版> が出ています」 and 「n つを更新する」, while they are updated, and how it ended), the table of the
//! machines and 「マシンを足す」, drawn from the library's [`gasho_installer::dashboard::Dashboard`]. The table is drawn
//! with divs, as the design has it: egpui's `DataTable` sorts, searches and selects, which this table does not, and its
//! cells hold buttons for the installer.

use std::f32::consts::TAU;
use std::time::Duration;

use egpui::form::Input;
use egpui::{ActiveTheme, Button, ButtonSize, ButtonVariant, Dialog, Icon, IconName, Theme};
use gasho_installer::canary;
use gasho_installer::dashboard::{Band, Cell, Column, Row};
use gasho_installer::flow::{Line, RowId, Tone};
use gasho_installer::update::{INSTALLER_RELEASE_PAGE, NewInstaller, Way};
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, Div, FontWeight, Window, div, prelude::*, px,
    radians, relative,
};

use super::Installer;
use super::guide::open_page;
use crate::theme;

/// The channel the installer is released on: Beta alone, until it goes in Stable.
const CHANNEL: &str = "Beta チャネル";
/// The part of the table's width that the machines' column takes, as the design has it.
const MACHINE_COLUMN: f32 = 0.28;

/// A number for a turning mark that is no cell's: past the cells' ([`slot`]).
const BAND_TURNING: usize = usize::MAX;
const CHECK_TURNING: usize = usize::MAX - 1;
const INSTALLER_TURNING: usize = usize::MAX - 2;

pub(super) fn render(installer: &Installer, cx: &Context<Installer>) -> AnyElement {
    let theme = cx.theme().clone();
    let rows = installer.dashboard.rows();
    let check = if installer.dashboard.checking() {
        turning(CHECK_TURNING, "調べています", 14., &theme)
            .px(px(12.))
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .into_any_element()
    } else {
        Button::new("check-updates")
            .label("更新を調べる")
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Sm)
            .disabled(installer.dashboard.updating() || installer.dashboard.replacing())
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.check_updates(cx)))
            .into_any_element()
    };
    let installer_update = installer
        .dashboard
        .installer_update()
        .map(|new| installer_release(installer, new, &theme, cx));
    let band = div()
        .flex_none()
        .min_h(px(60.))
        .px(px(40.))
        .py(px(8.))
        .border_b_1()
        .border_color(theme.border)
        .flex()
        .items_center()
        .gap(px(12.))
        .child(super::logo(22., 0.))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Gasho インストーラー"),
        )
        .child(
            div()
                .ml_auto()
                .text_size(px(13.))
                .text_color(theme.text_secondary)
                .child(format!("{} · {CHANNEL}", env!("CARGO_PKG_VERSION"))),
        )
        .children(installer_update)
        .child(check);
    let heading = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .text_size(px(24.))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(relative(1.3))
                .child("マシン"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(theme.text_secondary)
                .child(format!("{} 台", rows.len())),
        )
        .child(
            div().ml_auto().child(
                Button::new("add-machine")
                    .label("マシンを足す")
                    .variant(ButtonVariant::Outline)
                    .left_icon(Icon::new(IconName::Plus).size(px(16.)))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_add(cx))),
            ),
        );
    // None of what is in the page shrinks to fit the window: it scrolls.
    let table = div()
        .flex_none()
        .flex()
        .flex_col()
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .rounded(px(14.))
        .overflow_hidden()
        .text_size(px(13.))
        .child(head(&theme))
        .children(
            rows.into_iter()
                .enumerate()
                .map(|(at, row)| machine_row(row, at == 0, installer.dashboard.replacing(), &theme, cx)),
        );
    let main = div()
        .id("dashboard")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .px(px(40.))
        .pt(px(28.))
        .pb(px(32.))
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(ended(&theme))
        .child(heading)
        .when_some(installer.dashboard.band(), |main, band| {
            main.child(update_band(band, installer.dashboard.replacing(), &theme, cx))
        })
        .when_some(installer.dashboard.installer_failure(), |main, why| {
            main.child(div().text_size(px(13.)).text_color(theme.destructive).child(why))
        })
        .when_some(installer.notice.clone(), |main, notice| {
            main.child(div().text_size(px(13.)).text_color(theme::warning()).child(notice))
        })
        .child(table)
        .child(
            div()
                .mt(px(-6.))
                .text_size(px(12.))
                .text_color(theme.text_muted)
                .child("—：そのマシンには入れられません。Hub は 1 台にだけ入ります。"),
        );
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(band)
        .child(main)
        .child(add_dialog(installer, &theme, cx))
        .into_any_element()
}

/// That no version comes after this one, and where its work goes on.
fn ended(theme: &Theme) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(14.))
        .px(px(16.))
        .py(px(12.))
        .rounded(px(12.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.surface)
        .child(div().flex_1().min_w_0().child(canary::DASHBOARD))
        .child(open_page(ButtonVariant::Outline, ButtonSize::Sm, theme.text_primary))
}

/// The installer's new release, in the band at the top: 「更新する」, that it is made ready, or 「開く」 where the
/// installer cannot replace itself.
fn installer_release(installer: &Installer, new: &NewInstaller, theme: &Theme, cx: &Context<Installer>) -> AnyElement {
    let version = &new.version;
    let release = div().min_w_0().flex().items_center().gap(px(12.)).text_size(px(13.));
    if installer.dashboard.replacing() {
        return release
            .text_color(theme.text_secondary)
            .child(spinner(INSTALLER_TURNING, 14., theme))
            .child(format!(
                "インストーラー {version} に更新しています。終わると開き直します"
            ))
            .into_any_element();
    }
    let page = format!("{INSTALLER_RELEASE_PAGE}{version}");
    release
        .child(
            div()
                .min_w_0()
                .child(
                    div()
                        .text_color(theme::warning())
                        .child(format!("インストーラー {version} が出ています")),
                )
                .when(new.way == Way::Move, |told| {
                    told.child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text_secondary)
                            .child("アプリケーションフォルダに移して開き直すと、ここから更新できます"),
                    )
                }),
        )
        .child(match new.way {
            Way::Replace => Button::new("update-installer")
                .label("更新する")
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Sm)
                .disabled(installer.dashboard.working() || installer.dashboard.checking())
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.update_installer(cx))),
            Way::Move | Way::Page => Button::new("installer-release")
                .label("開く")
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Sm)
                .right_icon(Icon::new(IconName::ExternalLink).size(px(14.)))
                .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| cx.open_url(&page)),
        })
        .into_any_element()
}

/// What is above the table once the latest releases are read: what is out and 「n つを更新する」, the updates as they
/// go, or how they ended. With `waits`, nothing is there to press: the installer is about to end.
fn update_band(band: Band, waits: bool, theme: &Theme, cx: &Context<Installer>) -> AnyElement {
    let frame = || div().flex_none().flex().items_center().rounded(px(12.)).border_1();
    match band {
        Band::Available { text, count, reopens } => frame()
            .gap(px(14.))
            .px(px(16.))
            .py(px(12.))
            .border_color(theme::warning().opacity(0.35))
            .bg(theme::warning().opacity(0.07))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(text))
                    .when(reopens, |said| {
                        said.child(
                            div()
                                .text_size(px(13.))
                                .text_color(theme.text_secondary)
                                .child("Desktop アプリは、更新のあと開き直します。"),
                        )
                    }),
            )
            .child(
                Button::new("update-all")
                    .label(format!("{count} つを更新する"))
                    .variant(ButtonVariant::Primary)
                    .disabled(waits)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.update_all(cx))),
            )
            .into_any_element(),
        Band::Updating { text, done, total } => frame()
            .gap(px(12.))
            .h(px(62.))
            .px(px(16.))
            .border_color(theme.border)
            .bg(theme.surface)
            .child(spinner(BAND_TURNING, 14., theme))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(text))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.text_secondary)
                    .child(format!("{done} / {total}")),
            )
            .into_any_element(),
        Band::Done { text, failed } => {
            let (color, icon) = if failed {
                (theme::warning(), IconName::TriangleAlert)
            } else {
                (theme::success(), IconName::CircleCheck)
            };
            frame()
                .gap(px(10.))
                .h(px(62.))
                .pl(px(16.))
                .pr(px(8.))
                .border_color(color.opacity(0.3))
                .bg(color.opacity(0.06))
                .child(Icon::new(icon).size(px(16.)).color(color))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(text))
                .child(
                    div().ml_auto().child(
                        Button::new("close-band")
                            .label("閉じる")
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Sm)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_band(cx))),
                    ),
                )
                .into_any_element()
        }
    }
}

/// The table's head: each column's name, with its program under it.
fn head(theme: &Theme) -> Div {
    div()
        .flex()
        .border_b_1()
        .border_color(theme.border)
        .child(
            div()
                .flex_none()
                .w(relative(MACHINE_COLUMN))
                .px(px(14.))
                .py(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .child("マシン"),
        )
        .children(Column::ALL.map(|column| {
            div()
                .flex_1()
                .min_w_0()
                .px(px(14.))
                .py(px(10.))
                .flex()
                .flex_col()
                .child(div().font_weight(FontWeight::MEDIUM).child(column.label()))
                .child(
                    div()
                        .font_family(theme.font_mono.clone())
                        .text_size(px(11.))
                        .text_color(theme.text_muted)
                        .child(column.program()),
                )
        }))
}

fn machine_row(row: Row, first: bool, waits: bool, theme: &Theme, cx: &Context<Installer>) -> AnyElement {
    let id = row.id;
    let icon = if row.here {
        IconName::PanelsTopLeft
    } else {
        IconName::Server
    };
    let system = match &row.system {
        Some(system) => div()
            .text_size(px(12.))
            .text_color(theme.text_secondary)
            .child(system.clone())
            .into_any_element(),
        None => turning(slot(id, None), "接続中", 11., theme)
            .text_size(px(12.))
            .into_any_element(),
    };
    let machine = div()
        .flex_none()
        .w(relative(MACHINE_COLUMN))
        .min_w_0()
        .px(px(14.))
        .py(px(12.))
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .flex_none()
                .size(px(34.))
                .rounded(px(9.))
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
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(14.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(row.name.clone()),
                        )
                        .when(!row.address.is_empty(), |name| {
                            name.child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(theme.font_mono.clone())
                                    .text_size(px(11.))
                                    .text_color(theme.text_secondary)
                                    .child(row.address.clone()),
                            )
                        }),
                )
                .child(system)
                .children(row.lines.iter().map(|line| note(line, theme))),
        );
    div()
        .flex()
        .items_center()
        .when(!first, |item| item.border_t_1().border_color(theme.border))
        .child(machine)
        .children(Column::ALL.map(|column| {
            div().flex_1().min_w_0().px(px(14.)).py(px(12.)).child(cell(
                id,
                column,
                &row.cells[column.index()],
                waits,
                theme,
                cx,
            ))
        }))
        .into_any_element()
}

/// A number for each cell of the table, for its button's and its turning mark's ids; `None` for the row's 「接続中」.
fn slot(row: RowId, column: Option<Column>) -> usize {
    let row = match row {
        RowId::Here => 0,
        RowId::Machine(at) => at + 1,
    };
    let column = column.map_or(Column::ALL.len(), |column| column.index());
    row * (Column::ALL.len() + 1) + column
}

/// A turning mark of `size` px, numbered `at` among the window's: work that goes on.
fn spinner(at: usize, size: f32, theme: &Theme) -> impl IntoElement {
    Icon::new(IconName::LoaderCircle)
        .size(px(size))
        .color(theme.text_primary)
        .with_animation(
            ("turning-cell", at),
            Animation::new(Duration::from_millis(900)).repeat(),
            |icon, t| icon.rotate(radians(t * TAU)),
        )
}

/// A turning mark of `size` px before `label`: work that goes on.
fn turning(at: usize, label: &'static str, size: f32, theme: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .whitespace_nowrap()
        .text_color(theme.text_secondary)
        .child(spinner(at, size, theme))
        .child(label)
}

fn cell(row: RowId, column: Column, cell: &Cell, waits: bool, theme: &Theme, cx: &Context<Installer>) -> AnyElement {
    let at = slot(row, Some(column));
    let button = |label: &'static str| {
        Button::new(("cell", at))
            .label(label)
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Sm)
            .disabled(waits)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.press_cell(row, column, cx)))
            .into_any_element()
    };
    match cell {
        Cell::Installed(text) => div()
            .flex()
            .items_center()
            .gap(px(6.))
            .whitespace_nowrap()
            .child(Icon::new(IconName::CircleCheck).size(px(16.)).color(theme::success()))
            .child(div().font_weight(FontWeight::MEDIUM).child(text.clone()))
            .into_any_element(),
        Cell::Install => button("インストール"),
        Cell::Login => button("ログインする"),
        Cell::Busy(label) => turning(at, label, 14., theme).into_any_element(),
        Cell::Old(version) => div()
            .flex()
            .items_center()
            .gap(px(6.))
            .whitespace_nowrap()
            .text_color(theme::warning())
            .font_weight(FontWeight::MEDIUM)
            .child("→")
            .child(version.clone())
            .into_any_element(),
        Cell::Failed(label) => div()
            .flex()
            .items_center()
            .gap(px(6.))
            .whitespace_nowrap()
            .text_color(theme.destructive)
            .font_weight(FontWeight::MEDIUM)
            .child(Icon::new(IconName::CircleAlert).size(px(16.)).color(theme.destructive))
            .child(*label)
            .into_any_element(),
        Cell::Unavailable => div().text_color(theme.text_muted).child("—").into_any_element(),
    }
}

/// A line under a row's system.
fn note(line: &Line, theme: &Theme) -> Div {
    let color = match line.tone {
        Tone::Muted => theme.text_muted,
        Tone::Success => theme::success(),
        Tone::Warning => theme::warning(),
        Tone::Error => theme.destructive,
    };
    div().text_size(px(13.)).text_color(color).child(line.text.clone())
}

/// 「マシンを足す」: the dialog that adds an SSH destination. Drawn while it is closed too, as egpui's dialog asks.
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
        .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child("マシンを足す"))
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
                .child("足せるのは、この機器から一度 SSH で接続したことのあるマシンだけです。足したあと、表の「インストール」で入れます。"),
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
