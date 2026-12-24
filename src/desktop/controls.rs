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
    div, px, relative, rgb,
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
    pub rail: Hsla,
    pub warn: Hsla,
    pub amber: Hsla,
    pub dark: bool,
}
impl Palette {
    pub fn new(cx: &App) -> Self {
        let dark = cx.theme().is_dark();
        let tone = |l, d| Hsla::from(rgb(if dark { d } else { l }));
        Self {
            bg: tone(0xffffff, 0x151b20),
            panel: tone(0xf5f9f7, 0x1c272a),
            faint: tone(0xedf5f1, 0x253639),
            ink: tone(0x162f29, 0xeaf0f4),
            subtle: tone(0x4c6760, 0xabbcc7),
            line: tone(0xd6e4de, 0x32424b),
            muted_line: tone(0xa8c6ba, 0x52636c),
            accent: tone(0x00775a, 0x6ad9c4),
            tinted: tone(0xe4f4ed, 0x173b38),
            error: tone(0xb13934, 0xff9a91),
            rail: tone(0xeff7f3, 0x172b28),
            amber: tone(0xfff6e5, 0x3c3020),
            warn: tone(0x94500d, 0xffc77d),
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
        .min_w_0()
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .line_height(px(20.))
        .child(text.into())
}
pub(super) fn note(text: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .min_w_0()
        .text_size(px(13.5))
        .line_height(px(19.))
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
        .rounded(px(14.))
        .bg(p.bg)
}
pub(super) fn tag(text: impl Into<SharedString>, active: bool, p: Palette) -> Div {
    div()
        .text_size(px(12.))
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
        self.toggle_in(title, sub, checked, cx, move |app, checked, _, _| {
            apply(app, checked)
        })
    }

    pub(super) fn toggle_in(
        &self,
        title: &'static str,
        sub: &'static str,
        checked: bool,
        cx: &Cx,
        apply: impl Fn(&mut Self, bool, &mut Window, &mut Cx) + 'static,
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
                    .on_change(cx.listener(move |app, v: &bool, w, cx| {
                        apply(app, *v, w, cx);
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

pub(super) fn count(n: usize) -> String {
    let v = n.to_string();
    let mut s = String::new();
    for (i, c) in v.chars().enumerate() {
        if i > 0 && (v.len() - i).is_multiple_of(3) {
            s.push('\u{a0}');
        }
        s.push(c);
    }
    s
}
pub(super) fn task_label(task: Mode) -> &'static str {
    match task {
        Mode::Area => "Obec alebo územie",
        Mode::Coverage => "Trasa alebo štvorce",
        Mode::Points => "Stanovištia",
        Mode::Zones => "Pôvodné zóny",
        Mode::Frequencies => "Frekvencie LTE + 5G",
    }
}
pub(super) fn decimal(v: f64) -> String {
    format!("{v:.2}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
        .replace('-', "−")
}
pub(super) fn network((mcc, mnc): (u16, u16)) -> String {
    match (mcc, mnc) {
        (231, 1) => "Orange".into(),
        (231, 2) => "Telekom".into(),
        (231, 3) => "4ka".into(),
        (231, 6) => "O2".into(),
        _ => format!("{mcc}/{mnc}"),
    }
}
pub(super) fn section(text: impl Into<SharedString>) -> Div {
    label(text)
        .text_size(px(17.))
        .line_height(px(24.))
        .font_weight(FontWeight::SEMIBOLD)
}
pub(super) fn intro(
    title: impl Into<SharedString>,
    sub: impl Into<SharedString>,
    p: Palette,
) -> Div {
    col()
        .gap(px(7.))
        .child(
            heading(title)
                .text_size(px(30.))
                .line_height(px(38.))
                .font_weight(FontWeight::BOLD),
        )
        .child(note(sub, p).text_size(px(15.)).line_height(px(22.)))
}
pub(super) fn notice(text: impl Into<SharedString>, warn: bool, p: Palette) -> Div {
    row()
        .items_start()
        .rounded(px(10.))
        .p_3()
        .gap_3()
        .bg(if warn { p.amber } else { p.panel })
        .child(icon(
            if warn {
                Glyph::TriangleAlert
            } else {
                Glyph::Info
            },
            17.,
            if warn { p.warn } else { p.subtle },
        ))
        .child(
            note(text, p)
                .flex_1()
                .text_color(if warn { p.warn } else { p.subtle }),
        )
}
impl Desktop {
    pub(super) fn jump(
        &self,
        id: &'static str,
        glyph: Glyph,
        title: &'static str,
        target: Page,
        cx: &Cx,
    ) -> Button {
        action(id, glyph, title)
            .ghost()
            .disabled(self.locked())
            .on_click(cx.listener(move |a, _, _, cx| a.navigate(target, cx)))
    }
    pub(super) fn task_name(&self) -> &'static str {
        let task = if matches!(self.page, Page::Results | Page::Output | Page::Pdf) {
            self.output_task()
        } else {
            self.task
        };
        self.flow.label(task)
    }
    pub(super) fn site_name(&self) -> &'static str {
        match self.task {
            Mode::Points => "stanovíšť",
            Mode::Area => "zón",
            _ if self.zone == 0 => "úsekov",
            _ => "štvorcov",
        }
    }
}
