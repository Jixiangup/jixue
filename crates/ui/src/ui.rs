//! Shared application presentation, composed from official GPUI Kit components.

use gpui_kit::component::{ActiveTheme, TitleBar, toolbar::Toolbar};
use gpui_kit::{Div, ElementId, IntoElement, ParentElement, Styled, div, rems};

/// A bounded content column shared by tool and settings pages.
pub fn page_body() -> Div {
    div().p_6().max_w(rems(52.)).flex().flex_col().gap_6()
}

/// A page title and description; commands belong in the adjacent toolbar.
pub fn page_heading(
    title: impl IntoElement,
    description: impl IntoElement,
    cx: &gpui_kit::App,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_xl()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(description),
        )
}

/// Compose a page header with an official toolbar, preserving keyboard behavior.
pub fn page_header(heading: impl IntoElement, commands: Toolbar, cx: &gpui_kit::App) -> Div {
    div().border_b_1().border_color(cx.theme().border).child(
        div()
            .px_6()
            .py_4()
            .max_w(rems(52.))
            .flex()
            .items_center()
            .gap_4()
            .child(div().flex_1().min_w_0().child(heading))
            .child(commands),
    )
}

/// TitleBar owns window behavior; Toolbar arranges commands within it.
pub fn window_title_bar(id: impl Into<ElementId>, title: impl IntoElement) -> TitleBar {
    TitleBar::new().child(
        Toolbar::new(id).w_full().content(
            div()
                .flex_1()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .child(title),
        ),
    )
}
