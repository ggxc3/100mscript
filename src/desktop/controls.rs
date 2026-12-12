use super::*;
pub(super) use gpui_kit::{
    Div, ExternalPaths, FontWeight, Hsla, SharedString,
    assets::IconName as Glyph,
    component::{
        ActiveTheme, Disableable, Icon, Sizable, Theme, ThemeMode,
        button::{Button, ButtonVariants},
        checkbox::Checkbox,
        input::Input,
        select::Select,
        switch::Switch,
    },
    div, px, relative, rgb, svg,
};

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub bg: Hsla,
    pub panel: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub subtle: Hsla,
    pub accent: Hsla,
    pub tinted: Hsla,
    pub muted_line: Hsla,
    pub error: Hsla,
    pub dark: bool,
}
impl Palette {
    pub fn new(cx: &App) -> Self {
        let dark = cx.theme().is_dark();
        let tone = |l, d| Hsla::from(rgb(if dark { d } else { l }));
        Self {
            bg: tone(0xffffff, 0x151b20),
            panel: tone(0xf6f8f9, 0x1c242a),
            faint: tone(0xeff3f5, 0x253139),
            ink: tone(0x18272e, 0xeaf0f4),
            subtle: tone(0x586b75, 0xabbcc7),
            line: tone(0xdce3e7, 0x32424b),
            muted_line: tone(0xb9c9cf, 0x52636c),
            accent: tone(0x006e63, 0x6ad9c4),
            tinted: tone(0xe4f5ef, 0x173b38),
            error: tone(0xb13934, 0xff9a91),
            dark,
        }
    }
}
pub(super) fn theme(dark: bool, cx: &mut App) {
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    let p = Palette::new(cx);
    Theme::update(cx, |t| {
        t.primary = p.accent;
        t.primary_foreground = p.bg;
        t.primary_hover = rgb(if dark { 0x85e4d2 } else { 0x005e56 }).into();
        t.primary_active = rgb(if dark { 0x52c5b0 } else { 0x00524b }).into();
        t.button_primary = t.primary;
        t.button_primary_foreground = t.primary_foreground;
        t.button_primary_hover = t.primary_hover;
        t.button_primary_active = t.primary_active;
        t.foreground = p.ink;
        t.background = p.bg;
        t.muted = p.faint;
        t.muted_foreground = p.subtle;
        t.border = p.line;
        t.ring = p.accent;
        t.radius = px(7.);
        t.font_size = px(14.);
    });
}
pub(super) fn row() -> Div {
    div().flex().flex_row().items_center().min_w_0()
}
pub(super) fn col() -> Div {
    div().flex().flex_col().min_w_0()
}
pub(super) fn spring() -> Div {
    div().flex_1().min_w_0()
}
pub(super) fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(21.))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(px(28.))
        .child(text.into())
}
pub(super) fn label(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .line_height(px(19.))
        .child(text.into())
}
pub(super) fn note(text: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .text_size(px(12.5))
        .line_height(px(18.))
        .text_color(p.subtle)
        .child(text.into())
}
pub(super) fn icon(glyph: Glyph, n: f32, color: Hsla) -> Icon {
    Icon::new(glyph).with_size(px(n)).text_color(color)
}
pub(super) fn rule(p: Palette) -> Div {
    div().w_full().h(px(1.)).flex_shrink_0().bg(p.line)
}
pub(super) fn panel(p: Palette) -> Div {
    col()
        .flex_shrink_0()
        .border_1()
        .border_color(p.line)
        .rounded(px(11.))
        .bg(p.bg)
}
pub(super) fn tag(text: impl Into<SharedString>, active: bool, p: Palette) -> Div {
    div()
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .px(px(7.))
        .py(px(2.))
        .rounded(px(5.))
        .bg(if active { p.tinted } else { p.faint })
        .text_color(if active { p.accent } else { p.subtle })
        .child(text.into())
}
pub(super) fn tool(
    id: impl Into<gpui_kit::ElementId>,
    glyph: Glyph,
    title: impl Into<SharedString>,
) -> Button {
    let title = title.into();
    Button::new(id)
        .ghost()
        .icon(glyph)
        .accessibility_label(title.clone())
        .tooltip(title)
}
pub(super) fn action(
    id: impl Into<gpui_kit::ElementId>,
    glyph: Glyph,
    title: &'static str,
) -> Button {
    Button::new(id).icon(glyph).label(title)
}
pub(super) fn page_title(title: &'static str, sub: &'static str, p: Palette) -> Div {
    col().gap(px(4.)).child(heading(title)).child(note(sub, p))
}
pub(super) fn pair(a: impl IntoElement, b: impl IntoElement) -> Div {
    row()
        .w_full()
        .items_start()
        .gap(px(14.))
        .child(col().flex_1().child(a))
        .child(col().flex_1().child(b))
}
impl Desktop {
    pub(super) fn editor(
        &self,
        field: &Field,
        title: &'static str,
        unit: &'static str,
        p: Palette,
    ) -> Div {
        col().gap(px(6.)).child(label(title)).child(
            Input::new(field)
                .id(title)
                .aria_label(title)
                .disabled(self.locked())
                .when(!unit.is_empty(), |el| el.suffix(note(unit, p))),
        )
    }
    pub(super) fn dropdown(
        &self,
        field: &Choice,
        title: &'static str,
        placeholder: &'static str,
        clear: bool,
    ) -> Div {
        col().gap(px(6.)).child(label(title)).child(
            Select::new(field)
                .w_full()
                .placeholder(placeholder)
                .accessibility_label(title)
                .highlight_matches(true)
                .search_placeholder("Hľadať stĺpec…")
                .cleanable(clear)
                .disabled(self.locked()),
        )
    }
    pub(super) fn toggle(
        &self,
        title: &'static str,
        sub: &'static str,
        checked: bool,
        cx: &Cx,
        apply: impl Fn(&mut Self, bool) + 'static,
    ) -> Div {
        let p = Palette::new(cx);
        row()
            .gap(px(12.))
            .py(px(13.))
            .child(
                col()
                    .flex_1()
                    .gap(px(2.))
                    .child(label(title))
                    .when(!sub.is_empty(), |v| v.child(note(sub, p))),
            )
            .child(
                Switch::new(title)
                    .checked(checked)
                    .color(p.accent)
                    .disabled(self.locked())
                    .accessibility_label(title)
                    .on_change(cx.listener(move |app, v: &bool, _, cx| {
                        apply(app, *v);
                        app.change(cx);
                    })),
            )
    }
    pub(super) fn folder_button(&self, id: impl Into<gpui_kit::ElementId>, path: String) -> Button {
        tool(
            id,
            Glyph::FolderOpen,
            format!("Zobraziť v priečinku · {path}"),
        )
        .on_click(move |_, _, cx| cx.reveal_path(Path::new(&path)))
    }
    pub(super) fn copy_button(
        &self,
        id: impl Into<gpui_kit::ElementId>,
        text: String,
        cx: &Cx,
    ) -> Button {
        tool(id, Glyph::Copy, "Skopírovať cestu").on_click(cx.listener(move |app, _, _, cx| {
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.clone()));
            app.flash("Cesta skopírovaná.", cx);
        }))
    }
}
