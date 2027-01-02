// SPDX-FileCopyrightText: 2027 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! What the first open shows: how Gasho Canary goes in, in the library's words ([`gasho_installer::canary`]), and the
//! button that opens its page, which the dashboard has too ([`open_page`]).

use egpui::{ActiveTheme, Button, ButtonSize, ButtonVariant, Icon, IconName};
use gasho_installer::canary;
use gpui::{AnyElement, App, ClickEvent, Context, FontWeight, Hsla, Window, div, prelude::*, px, relative};

use super::Installer;
use crate::theme;

pub(super) fn render(installer: &Installer, cx: &Context<Installer>) -> AnyElement {
    let theme = cx.theme().clone();
    let steps = canary::steps(&installer.os).into_iter().enumerate();
    let list = div()
        .w_full()
        .flex()
        .flex_col()
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .rounded(px(14.))
        .children(steps.map(|(at, step)| {
            div()
                .flex()
                .gap(px(14.))
                .px(px(20.))
                .py(px(14.))
                .text_size(px(15.))
                .when(at > 0, |row| row.border_t_1().border_color(theme.border))
                .child(
                    div()
                        .flex_none()
                        .text_color(theme.text_secondary)
                        .child(format!("{}", at + 1)),
                )
                .child(div().flex_1().min_w_0().child(step))
        }));
    div()
        .id("guide")
        .size_full()
        .overflow_y_scroll()
        .child(
            div()
                .min_h_full()
                .px(px(40.))
                .py(px(32.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w_full()
                        .max_w(px(460.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(24.))
                        .child(super::logo(72., 0.))
                        .child(
                            div()
                                .text_size(px(28.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(relative(1.3))
                                .child(canary::HEADING),
                        )
                        .child(list)
                        .child(open_page(ButtonVariant::Primary, ButtonSize::Lg, theme.bg))
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(theme.text_secondary)
                                .child(canary::ENDED),
                        )
                        .when_some(installer.notice.clone(), |main, notice| {
                            main.child(div().text_size(px(13.)).text_color(theme::warning()).child(notice))
                        }),
                ),
        )
        .into_any_element()
}

/// 「ダウンロードのページを開く」, in the browser. `icon` is the color of the variant's label: an icon does not take it.
pub(super) fn open_page(variant: ButtonVariant, size: ButtonSize, icon: Hsla) -> Button {
    Button::new("open-download-page")
        .label(canary::OPEN_PAGE)
        .variant(variant)
        .size(size)
        .right_icon(Icon::new(IconName::ExternalLink).size(px(16.)).color(icon))
        .on_click(|_: &ClickEvent, _: &mut Window, cx: &mut App| cx.open_url(canary::DOWNLOAD_PAGE))
}
