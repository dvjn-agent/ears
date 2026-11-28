// Shared look: the palette from the old web UI's CSS tokens, and the small
// pieces every view uses (cards, buttons, icon buttons, a dropdown).

pub mod dictate;
pub mod history;
pub mod main;
pub mod overlay;
pub mod settings;

use std::borrow::Cow;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The CSS custom properties of the web UI, light and dark.
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Rgba,
    pub surface: Rgba,
    pub raised: Rgba,
    pub line: Rgba,
    pub line2: Rgba,
    pub text: Rgba,
    pub dim: Rgba,
    pub faint: Rgba,
    pub accent: Rgba,
    pub accent_ink: Rgba,
    pub accent_soft: Rgba,
    pub rec: Rgba,
    pub rec_ink: Rgba,
    pub rec_soft: Rgba,
    pub ok: Rgba,
    pub warn: Rgba,
    pub warn_soft: Rgba,
    pub err: Rgba,
    pub err_soft: Rgba,
    pub dark: bool,
}

/// System appearance, overridable with EARS_APPEARANCE=light|dark.
pub fn appearance(window: &Window) -> WindowAppearance {
    match std::env::var("EARS_APPEARANCE").as_deref() {
        Ok("dark") => WindowAppearance::Dark,
        Ok("light") => WindowAppearance::Light,
        _ => window.appearance(),
    }
}

pub fn is_dark(window: &Window) -> bool {
    matches!(
        appearance(window),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

/// Follow the system appearance and give gpui-component's inputs the
/// palette's colors; its own theme leaves them nearly invisible on our cards.
pub fn sync_theme(window: &mut Window, cx: &mut App) {
    use gpui_kit::component::Theme;
    Theme::change(appearance(window), None, cx);
    let p = palette(window);
    Theme::update(cx, |t| {
        t.background = p.bg.into();
        t.foreground = p.text.into();
        t.input = (if p.dark { p.line2 } else { p.line }).into();
        t.ring = p.accent.into();
    });
}

pub fn palette(window: &Window) -> Palette {
    palette_for(is_dark(window))
}

pub fn palette_for(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: rgb(0x17181b),
            surface: rgb(0x1f2125),
            raised: rgb(0x292b31),
            line: rgb(0x32353c),
            line2: rgb(0x4d515a),
            text: rgb(0xecedef),
            dim: rgb(0xb3b7be),
            faint: rgb(0x969ba3),
            accent: rgb(0x8aa4ff),
            accent_ink: rgb(0x0e1533),
            accent_soft: rgba(0x8aa4ff24),
            rec: rgb(0xff6f61),
            rec_ink: rgb(0x2b0b08),
            rec_soft: rgba(0xff6f6121),
            ok: rgb(0x4fc890),
            warn: rgb(0xf0b35a),
            warn_soft: rgba(0xf0b35a1f),
            err: rgb(0xff8578),
            err_soft: rgba(0xff6f611f),
            dark,
        }
    } else {
        Palette {
            bg: rgb(0xf5f5f2),
            surface: rgb(0xffffff),
            raised: rgb(0xecece8),
            line: rgb(0xdcdcd6),
            line2: rgb(0x8e9197),
            text: rgb(0x1b1c1f),
            dim: rgb(0x4f5359),
            faint: rgb(0x666a71),
            accent: rgb(0x3554d1),
            accent_ink: rgb(0xffffff),
            accent_soft: rgba(0x3554d11a),
            rec: rgb(0xd63a2c),
            rec_ink: rgb(0xffffff),
            rec_soft: rgba(0xd63a2c17),
            ok: rgb(0x15774b),
            warn: rgb(0x8a5a00),
            warn_soft: rgba(0xbe82001f),
            err: rgb(0xb3281c),
            err_soft: rgba(0xd63a2c14),
            dark,
        }
    }
}

/// Our icons on top of the ones gpui-kit bundles.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: &'static [u8] = match path {
            "ears/mic.svg" => include_bytes!("../../assets/mic.svg"),
            "ears/copy.svg" => include_bytes!("../../assets/copy.svg"),
            "ears/x.svg" => include_bytes!("../../assets/x.svg"),
            "ears/trash.svg" => include_bytes!("../../assets/trash.svg"),
            "ears/refresh.svg" => include_bytes!("../../assets/refresh.svg"),
            "ears/chevron.svg" => include_bytes!("../../assets/chevron.svg"),
            "ears/brand.svg" => include_bytes!("../../assets/brand.svg"),
            "ears/mark.svg" => include_bytes!("../../assets/mark.svg"),
            _ => return gpui_kit::assets::Assets.load(path),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}

pub fn icon(path: &'static str, size: f32, color: Rgba) -> Svg {
    svg()
        .path(path)
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// A rounded panel with a border (`.card`, `.grp`).
pub fn card(p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .bg(p.surface)
        .border_1()
        .border_color(p.line)
        .rounded(px(10.))
        .overflow_hidden()
}

/// A rule between rows of a card.
pub fn rule(p: &Palette) -> Div {
    div().h(px(1.)).flex_none().bg(p.line)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    Plain,
    Primary,
    Ghost,
    Danger,
}

/// A text button (`.btn`).
pub fn btn(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: BtnKind,
    p: &Palette,
) -> Stateful<Div> {
    let (bg, border, color) = match kind {
        BtnKind::Plain => (p.raised, p.line, p.text),
        BtnKind::Primary => (p.accent, p.accent, p.accent_ink),
        BtnKind::Ghost => (rgba(0), rgba(0), p.dim),
        BtnKind::Danger => (p.raised, p.line, p.err),
    };
    let (hover_bg, hover_border, hover_color) = match kind {
        BtnKind::Ghost => (p.raised, rgba(0), p.text),
        BtnKind::Primary => (bg, border, color),
        _ => (bg, p.line2, color),
    };
    div()
        .id(id)
        .h(px(28.))
        .px(px(11.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .rounded(px(6.))
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_color(color)
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| {
            s.bg(hover_bg)
                .border_color(hover_border)
                .text_color(hover_color)
        })
        .child(label.into())
}

/// A square icon button (`.ib`).
pub fn icon_btn(
    id: impl Into<ElementId>,
    path: &'static str,
    size: f32,
    danger: bool,
    p: &Palette,
) -> Stateful<Div> {
    let hover_color = if danger { p.err } else { p.text };
    let raised = p.raised;
    div()
        .id(id)
        .size(px(28.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .text_color(p.faint)
        .cursor_pointer()
        .hover(move |s| s.bg(raised).text_color(hover_color))
        .child(svg().path(path).size(px(size)).text_color(p.faint))
}

/// Dim a control and make it ignore the pointer.
pub fn disabled(el: Stateful<Div>, off: bool) -> Stateful<Div> {
    el.when(off, |d| d.opacity(0.5).cursor_default())
}

pub fn label(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text)
        .child(text.into())
}

pub fn hint(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .text_size(px(11.5))
        .text_color(p.faint)
        .line_height(rems(1.4))
        .child(text.into())
}

/// A settings row: label and hint on the left, controls on the right.
pub fn row(label_text: &'static str, hint_text: Option<SharedString>, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(12.))
        .py(px(9.))
        .min_h(px(46.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(label(label_text, p))
                .when_some(hint_text, |d, h| d.child(hint(h, p))),
        )
}

/// One choice of a dropdown.
#[derive(Clone)]
pub struct Choice {
    pub value: String,
    pub label: SharedString,
}

impl Choice {
    pub fn new(value: impl Into<String>, label: impl Into<SharedString>) -> Choice {
        Choice {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// A dropdown's trigger, and its menu when open. The owner keeps which
/// dropdown is open and closes it on pick or a click outside.
#[allow(clippy::too_many_arguments)]
pub fn dropdown(
    id: &'static str,
    choices: &[Choice],
    current: &str,
    width: Pixels,
    open: bool,
    enabled: bool,
    p: &Palette,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
    on_pick: impl Fn(String, &mut Window, &mut App) + 'static,
) -> Div {
    let current_label = choices
        .iter()
        .find(|c| c.value == current)
        .map(|c| c.label.clone())
        .unwrap_or_default();
    let line2 = p.line2;
    let on_pick = std::rc::Rc::new(on_pick);
    let on_toggle = std::rc::Rc::new(on_toggle);
    let close = on_toggle.clone();
    let trigger = div()
        .id(id)
        .w(width)
        .h(px(28.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(4.))
        .rounded(px(6.))
        .border_1()
        .border_color(p.line)
        .bg(p.bg)
        .text_size(px(12.5))
        .when(enabled, |d| {
            d.cursor_pointer()
                .hover(move |s| s.border_color(line2))
                .on_click(move |_, window, cx| on_toggle(window, cx))
        })
        .when(!enabled, |d| d.opacity(0.5))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(current_label),
        )
        .child(icon("ears/chevron.svg", 12., p.faint));

    let menu = open.then(|| {
        let raised = p.raised;
        deferred(
            anchored().snap_to_window_with_margin(px(8.)).child(
                div()
                    .id((id, 1usize))
                    .occlude()
                    .w(width)
                    .max_h(px(220.))
                    .overflow_y_scroll()
                    .p(px(4.))
                    .flex()
                    .flex_col()
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.line)
                    .rounded(px(6.))
                    .shadow_lg()
                    .on_mouse_down_out(move |_, window, cx| close(window, cx))
                    .children(choices.iter().enumerate().map(|(i, c)| {
                        let on_pick = on_pick.clone();
                        let value = c.value.clone();
                        let selected = c.value == current;
                        div()
                            .id((id, i + 2))
                            // The scrolling list would otherwise shrink the
                            // rows and clip their text.
                            .flex_none()
                            .px(px(8.))
                            .py(px(4.))
                            .rounded(px(4.))
                            .text_size(px(12.5))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .cursor_pointer()
                            .when(selected, |d| d.bg(p.accent_soft).text_color(p.accent))
                            .hover(move |s| s.bg(raised))
                            .on_click(move |_, window, cx| on_pick(value.clone(), window, cx))
                            .child(c.label.clone())
                    })),
            ),
        )
        .with_priority(1)
    });

    div()
        .relative()
        .flex_none()
        .child(trigger)
        .when_some(menu, |d, m| {
            d.child(div().absolute().top(px(30.)).left_0().child(m))
        })
}
