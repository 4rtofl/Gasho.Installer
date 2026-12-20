// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! 0: the logo, the name and 「インストールする」, coming in as the library's `title::frame` has them. A click
//! anywhere else plays it again.

use std::rc::Rc;

use egpui::{ActiveTheme, Button, ButtonSize};
use gasho_installer::flow::{Screen, Step};
use gasho_installer::title::{self, Frame, LOGO, RING};
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, Div, FontWeight, Hsla, Window, div, prelude::*, px,
    relative,
};

use super::Installer;

/// How far above the window's middle the logo's middle rests, and how far below it the name's and the button's tops
/// are, as the design has them.
const LOGO_ABOVE: f32 = 103.4;
const NAME_BELOW: f32 = 9.;
const NAME_HEIGHT: f32 = 60.;
const BUTTON_BELOW: f32 = 101.;

type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

pub(super) fn render(installer: &Installer, window: &Window, cx: &Context<Installer>) -> AnyElement {
    let size = window.viewport_size();
    let (width, height) = (f32::from(size.width), f32::from(size.height));
    let ring = cx.theme().text_primary.opacity(0.28);
    let start: Click = Rc::new(cx.listener(|this, _: &ClickEvent, _, cx| {
        this.go(Screen::Step(Step::Daemon), cx);
    }));
    div()
        .size_full()
        .relative()
        .child(
            div()
                .id("title-replay")
                .absolute()
                .inset_0()
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.title_play += 1;
                    cx.notify();
                })),
        )
        .child(div().absolute().inset_0().with_animation(
            ("title", installer.title_play),
            Animation::new(title::DURATION),
            move |stage, t| draw(stage, title::frame(t), width, height, ring, start.clone()),
        ))
        .into_any_element()
}

fn draw(stage: Div, frame: Frame, width: f32, height: f32, ring: Hsla, start: Click) -> Div {
    let (middle_x, middle_y) = (width / 2., height / 2.);
    let logo = LOGO * frame.logo_scale;
    let logo_y = middle_y - LOGO_ABOVE + frame.logo_drop;
    let ring_size = RING * frame.ring_scale;
    stage
        .child(
            div()
                .absolute()
                .left(px(middle_x - ring_size / 2.))
                .top(px(middle_y - ring_size / 2.))
                .size(px(ring_size))
                .rounded_full()
                .border_2()
                .border_color(ring.opacity(frame.ring_opacity)),
        )
        .child(
            div()
                .absolute()
                .left(px(middle_x - logo / 2.))
                .top(px(logo_y - logo / 2.))
                // The design moves the hands inside the logo it scales, so they move scaled.
                .child(super::logo(logo, frame.hands_apart * frame.logo_scale)),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(middle_y + NAME_BELOW + frame.name_drop))
                .h(px(NAME_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(46.))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(relative(1.))
                .opacity(frame.name_opacity)
                .child("Gasho"),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(middle_y + BUTTON_BELOW + frame.button_drop))
                .flex()
                .justify_center()
                .opacity(frame.button_opacity)
                .child(
                    // Above the click that plays the title again.
                    div().occlude().child(
                        Button::new("title-start")
                            .label("インストールする")
                            .size(ButtonSize::Lg)
                            .on_click(move |event, window, cx| start(event, window, cx)),
                    ),
                ),
        )
}
