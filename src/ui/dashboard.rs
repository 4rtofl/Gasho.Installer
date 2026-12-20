// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The dashboard: the band at the top (the installer's version and its channel), the table of the machines and
//! 「マシンを足す」, drawn from the library's [`gasho_installer::dashboard::Dashboard`]. The table is drawn with divs,
//! as the design has it: egpui's `DataTable` sorts, searches and selects, which this table does not, and its cells hold
//! buttons for the installer.

use std::f32::consts::TAU;
use std::time::Duration;

use egpui::{ActiveTheme, Button, ButtonSize, ButtonVariant, Icon, IconName, Theme};
use gasho_installer::dashboard::{Cell, Column, Row};
use gasho_installer::flow::RowId;
use gpui::{
    Animation, AnimationExt, AnyElement, ClickEvent, Context, Div, FontWeight, div, prelude::*, px, radians, relative,
};

use super::Installer;
use super::steps::{add_dialog, note};
use crate::theme;

/// The channel the installer is released on: Beta alone, until it goes in Stable.
const CHANNEL: &str = "Beta チャネル";
/// The part of the table's width that the machines' column takes, as the design has it.
const MACHINE_COLUMN: f32 = 0.28;

pub(super) fn render(installer: &Installer, cx: &Context<Installer>) -> AnyElement {
    let theme = cx.theme().clone();
    let rows = installer.dashboard.rows();
    let band = div()
        .flex_none()
        .h(px(60.))
        .px(px(40.))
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
        );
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
    let table = div()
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
                .map(|(at, row)| machine_row(row, at == 0, &theme, cx)),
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
        .child(heading)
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
        .child(add_dialog(
            installer,
            "マシンを足す",
            "足せるのは、この機器から一度 SSH で接続したことのあるマシンだけです。足したあと、表の「インストール」で入れます。",
            &theme,
            cx,
        ))
        .into_any_element()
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

fn machine_row(row: Row, first: bool, theme: &Theme, cx: &Context<Installer>) -> AnyElement {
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

/// A turning mark of `size` px before `label`: work that goes on.
fn turning(at: usize, label: &'static str, size: f32, theme: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .whitespace_nowrap()
        .text_color(theme.text_secondary)
        .child(
            Icon::new(IconName::LoaderCircle)
                .size(px(size))
                .color(theme.text_primary)
                .with_animation(
                    ("turning-cell", at),
                    Animation::new(Duration::from_millis(900)).repeat(),
                    |icon, t| icon.rotate(radians(t * TAU)),
                ),
        )
        .child(label)
}

fn cell(row: RowId, column: Column, cell: &Cell, theme: &Theme, cx: &Context<Installer>) -> AnyElement {
    let at = slot(row, Some(column));
    let button = |label: &'static str| {
        Button::new(("cell", at))
            .label(label)
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Sm)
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
        Cell::Busy(label) => turning(at, *label, 14., theme).into_any_element(),
        Cell::Unavailable => div().text_color(theme.text_muted).child("—").into_any_element(),
    }
}
