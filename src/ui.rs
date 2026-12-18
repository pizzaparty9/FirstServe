use crate::model::{
    blend_rgb, readable_on, relative_luminance, BrandConfig, BrandPreset, ThemeMode,
};
use egui::{
    Align2, Color32, FontId, Frame, Margin, Response, RichText, Rounding, Sense, Stroke, Ui, Vec2,
};
use std::sync::{OnceLock, RwLock};

pub const CREAM: Color32 = Color32::from_rgb(246, 242, 233);
pub const CARD: Color32 = Color32::from_rgb(255, 255, 255);
pub const INK: Color32 = Color32::from_rgb(27, 42, 36);
pub const MUTED: Color32 = Color32::from_rgb(107, 122, 114);
pub const FAINT: Color32 = Color32::from_rgb(150, 160, 153);
pub const GREEN: Color32 = Color32::from_rgb(30, 92, 69);
pub const GREEN_DARK: Color32 = Color32::from_rgb(23, 74, 55);
pub const GREEN_SOFT: Color32 = Color32::from_rgb(229, 240, 233);
pub const GREEN_LINE: Color32 = Color32::from_rgb(198, 219, 208);
pub const AMBER: Color32 = Color32::from_rgb(164, 96, 27);
pub const AMBER_SOFT: Color32 = Color32::from_rgb(250, 238, 219);
pub const RED: Color32 = Color32::from_rgb(164, 62, 45);
pub const RED_SOFT: Color32 = Color32::from_rgb(250, 233, 228);
pub const LINE: Color32 = Color32::from_rgb(231, 224, 212);
pub const WHITE: Color32 = Color32::WHITE;

/// Every colour the desk needs for one brand and one surface theme. The
/// defaults reproduce the original cream and forest-green look exactly.
#[derive(Clone, Copy)]
pub struct Palette {
    pub cream: Color32,
    pub card: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub line: Color32,
    pub primary: Color32,
    pub primary_soft: Color32,
    pub primary_line: Color32,
    pub on_primary: Color32,
    pub dark: bool,
}

impl Default for Palette {
    fn default() -> Self {
        Palette {
            cream: CREAM,
            card: CARD,
            ink: INK,
            muted: MUTED,
            faint: FAINT,
            line: LINE,
            primary: GREEN,
            primary_soft: GREEN_SOFT,
            primary_line: GREEN_LINE,
            on_primary: WHITE,
            dark: false,
        }
    }
}

static PALETTE: OnceLock<RwLock<Palette>> = OnceLock::new();

fn colour(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

pub fn palette() -> Palette {
    PALETTE
        .get_or_init(|| RwLock::new(Palette::default()))
        .read()
        .map(|guard| *guard)
        .unwrap_or_default()
}

/// The desk colours currently in use. These are functions rather than constants
/// so a gym's palette and Dark/Light choice can change them while the app runs.
pub fn cream() -> Color32 {
    palette().cream
}
pub fn card() -> Color32 {
    palette().card
}
pub fn ink() -> Color32 {
    palette().ink
}
pub fn muted() -> Color32 {
    palette().muted
}
pub fn faint() -> Color32 {
    palette().faint
}
pub fn line() -> Color32 {
    palette().line
}
pub fn primary() -> Color32 {
    palette().primary
}
pub fn primary_soft() -> Color32 {
    palette().primary_soft
}
pub fn primary_line() -> Color32 {
    palette().primary_line
}
pub fn on_primary() -> Color32 {
    palette().on_primary
}

/// Neutral inset panels: roster rows, list footers, summary strips. On the
/// light desk these are the original warm paper tints; on a dark desk they are
/// a slightly lifted card so text keeps its contrast.
pub fn soft_panel() -> Color32 {
    if palette().dark {
        Color32::from_rgb(36, 43, 39)
    } else {
        Color32::from_rgb(250, 248, 243)
    }
}
pub fn soft_row() -> Color32 {
    if palette().dark {
        Color32::from_rgb(41, 49, 44)
    } else {
        Color32::from_rgb(242, 238, 229)
    }
}
pub fn soft_chip() -> Color32 {
    if palette().dark {
        Color32::from_rgb(41, 49, 44)
    } else {
        Color32::from_rgb(242, 239, 231)
    }
}
/// Amber and red warning fills. They keep the same meaning on both surfaces;
/// only the lightness flips so the dark desk does not get a cream glare and
/// light text never lands on a pale card.
pub fn amber_soft() -> Color32 {
    if palette().dark {
        Color32::from_rgb(63, 48, 29)
    } else {
        AMBER_SOFT
    }
}
pub fn amber_line() -> Color32 {
    if palette().dark {
        Color32::from_rgb(112, 83, 42)
    } else {
        Color32::from_rgb(238, 213, 178)
    }
}
pub fn red_soft() -> Color32 {
    if palette().dark {
        Color32::from_rgb(59, 35, 31)
    } else {
        RED_SOFT
    }
}
/// Semantic text colours get a lighter shade on a dark surface but never stop
/// meaning what they meant: green is still paid/mastery, amber is still late,
/// red is still out/urgent.
pub fn green_text() -> Color32 {
    if palette().dark {
        Color32::from_rgb(122, 208, 164)
    } else {
        GREEN
    }
}
pub fn green_dark_text() -> Color32 {
    if palette().dark {
        Color32::from_rgb(160, 226, 192)
    } else {
        GREEN_DARK
    }
}
pub fn amber_text() -> Color32 {
    if palette().dark {
        Color32::from_rgb(232, 178, 96)
    } else {
        AMBER
    }
}
pub fn red_text() -> Color32 {
    if palette().dark {
        Color32::from_rgb(238, 152, 136)
    } else {
        RED
    }
}

/// Accents handed to buttons and stat cards are drawn as text. On a dark desk a
/// forest-green, amber or brick-red label would sink into the card, so lift only
/// those dark accents; light paper keeps the exact colour the coach picked.
fn accent_tone(c: Color32) -> Color32 {
    if !palette().dark {
        return c;
    }
    let rgb = [c.r(), c.g(), c.b()];
    if relative_luminance(rgb) < 0.4 {
        colour(blend_rgb(rgb, [255, 255, 255], 0.5))
    } else {
        c
    }
}

/// Pick a readable version of `fg` for a known `bg`. Badges pair a strong
/// colour with a soft fill, and the fill may be a light paper tone or a dark
/// tint depending on the surface theme; this keeps the badge legible either way.
fn readable_on_bg(fg: Color32, bg: Color32) -> Color32 {
    let fg_rgb = [fg.r(), fg.g(), fg.b()];
    let bg_rgb = [bg.r(), bg.g(), bg.b()];
    let fg_l = relative_luminance(fg_rgb);
    let bg_l = relative_luminance(bg_rgb);
    let ratio = (fg_l.max(bg_l) + 0.05) / (fg_l.min(bg_l) + 0.05);
    if ratio >= 3.0 {
        fg
    } else if bg_l < 0.4 {
        colour(blend_rgb(fg_rgb, [255, 255, 255], 0.55))
    } else {
        colour(blend_rgb(fg_rgb, [0, 0, 0], 0.45))
    }
}

/// The public form of the badge guard, for buttons that draw their own fill.
pub fn readable_text(fg: Color32, bg: Color32) -> Color32 {
    readable_on_bg(fg, bg)
}

/// The contrast guard used on coloured buttons and badges.
pub fn text_on(rgb: [u8; 3]) -> Color32 {
    colour(readable_on(rgb))
}

/// A preset swatch rectangle: two colour dots and a name. Selected presets get
/// a soft ring so a coach can see which one is active.
pub fn preset_swatch(ui: &mut Ui, preset: &BrandPreset, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(156.0, 44.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if selected {
        primary_soft()
    } else if resp.hovered() {
        primary_soft()
    } else {
        card()
    };
    ui.painter().rect_filled(rect, Rounding::same(10.0), fill);
    ui.painter().rect_stroke(
        rect,
        Rounding::same(10.0),
        Stroke::new(
            if selected { 2.0_f32 } else { 1.0_f32 },
            if selected { primary() } else { line() },
        ),
    );
    let dots = egui::pos2(rect.left() + 16.0, rect.center().y - 4.0);
    ui.painter()
        .circle_filled(dots, 7.0, colour(preset.primary));
    ui.painter()
        .circle_filled(dots + Vec2::new(11.0, 3.0), 6.0, colour(preset.accent));
    let text_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 34.0, rect.top()),
        egui::pos2(rect.right() - 6.0, rect.bottom()),
    );
    ui.painter().with_clip_rect(text_rect).text(
        egui::pos2(rect.left() + 36.0, rect.center().y - 4.0),
        Align2::LEFT_CENTER,
        preset.name,
        FontId::proportional(10.5),
        ink(),
    );
    resp
}

/// Draw a logo image if one loaded, otherwise the gym's initials on a coloured
/// rounded square. A moved, deleted or corrupted logo therefore falls back
/// cleanly instead of panicking or leaving an empty hole.
pub fn brand_mark(
    ui: &mut Ui,
    texture: Option<&egui::TextureHandle>,
    initials: &str,
    size: f32,
    bg: Color32,
    fg: Color32,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(size * 0.28), bg);
    if let Some(texture) = texture {
        let tsize = texture.size_vec2();
        if tsize.x > 0.0 && tsize.y > 0.0 {
            let inner = rect.shrink(size * 0.09);
            let scale = (inner.width() / tsize.x).min(inner.height() / tsize.y);
            let draw = Vec2::new(tsize.x * scale, tsize.y * scale);
            let image_rect = egui::Rect::from_center_size(inner.center(), draw);
            ui.painter().image(
                texture.id(),
                image_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            return;
        }
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        initials,
        FontId::proportional(size * 0.34),
        fg,
    );
}

/// Work out every desk colour for one brand without installing it. The wall and
/// flight screens use this so their own "apply to walls" switch can fall back to
/// the clean theme while the rest of the desk keeps the gym's palette.
pub fn palette_for(brand: &BrandConfig) -> Palette {
    let dark = brand.theme_mode == ThemeMode::Dark;
    let primary = brand.primary_color;
    if dark {
        // A dark desk needs a lighter version of the gym's colour for text,
        // links, tabs and button fills. The logo and wall boards still use the
        // exact brand colour, so the gym stays recognisable.
        let lift = blend_rgb(primary, [255, 255, 255], 0.46);
        Palette {
            cream: Color32::from_rgb(18, 23, 20),
            card: Color32::from_rgb(28, 35, 31),
            ink: Color32::from_rgb(243, 239, 230),
            muted: Color32::from_rgb(182, 192, 186),
            faint: Color32::from_rgb(139, 150, 143),
            line: Color32::from_rgb(54, 64, 58),
            primary: colour(lift),
            primary_soft: colour(blend_rgb([28, 35, 31], lift, 0.22)),
            primary_line: colour(blend_rgb([28, 35, 31], lift, 0.48)),
            on_primary: colour(readable_on(lift)),
            dark: true,
        }
    } else {
        Palette {
            cream: CREAM,
            card: CARD,
            ink: INK,
            muted: MUTED,
            faint: FAINT,
            line: LINE,
            primary: colour(primary),
            primary_soft: colour(blend_rgb([255, 255, 255], primary, 0.13)),
            primary_line: colour(blend_rgb([255, 255, 255], primary, 0.30)),
            on_primary: colour(readable_on(primary)),
            dark: false,
        }
    }
}

/// Swap the global desk colours without touching the egui widget style. Used to
/// draw the walls in their own brand and restore the desk's palette afterwards.
pub fn install_palette(palette: Palette) {
    if let Ok(mut guard) = PALETTE.get_or_init(|| RwLock::new(Palette::default())).write() {
        *guard = palette;
    }
}

/// Build and install the whole egui look from one brand. Light keeps the warm
/// cream desk; Dark uses graphite cards. The contrast guard chooses button text.
pub fn apply_brand(ctx: &egui::Context, brand: &BrandConfig) {
    let base = palette_for(brand);
    install_palette(base);
    let dark = base.dark;

    let mut style = (*ctx.style()).clone();
    style.visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    style.visuals.panel_fill = base.cream;
    style.visuals.window_fill = base.card;
    style.visuals.extreme_bg_color = if dark {
        Color32::from_rgb(20, 26, 23)
    } else {
        Color32::WHITE
    };
    style.visuals.faint_bg_color = if dark {
        Color32::from_rgb(33, 41, 36)
    } else {
        Color32::from_rgb(250, 248, 243)
    };
    style.visuals.override_text_color = Some(base.ink);
    style.visuals.selection.bg_fill = base.primary;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, base.on_primary);
    style.visuals.hyperlink_color = base.primary;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, base.line);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, base.ink);
    style.visuals.widgets.inactive.weak_bg_fill = base.card;
    style.visuals.widgets.inactive.bg_fill = base.card;
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, base.ink);
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, base.line);
    style.visuals.widgets.hovered.weak_bg_fill = base.primary_soft;
    style.visuals.widgets.hovered.bg_fill = base.primary_soft;
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, base.ink);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, base.primary_line);
    style.visuals.widgets.active.weak_bg_fill = base.primary_soft;
    style.visuals.widgets.active.bg_fill = base.primary_soft;
    // egui draws strong labels with this colour. It must stay the desk ink, or
    // every bold heading without its own colour disappears into the card.
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, base.ink);
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, base.primary_line);
    style.visuals.widgets.inactive.rounding = Rounding::same(10.0);
    style.visuals.widgets.hovered.rounding = Rounding::same(10.0);
    style.visuals.widgets.active.rounding = Rounding::same(10.0);
    style.visuals.window_rounding = Rounding::same(16.0);
    style.visuals.window_stroke = Stroke::new(1.0_f32, base.line);
    style.visuals.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 12.0),
        blur: 36.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if dark { 80 } else { 40 }),
    };
    style.visuals.popup_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 8.0),
        blur: 24.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if dark { 60 } else { 30 }),
    };
    style.spacing.item_spacing = Vec2::new(9.0, 9.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.interact_size.y = 32.0;
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 7.0,
        // A floating bar with a visible handle stays usable on both themes.
        foreground_color: true,
        dormant_handle_opacity: 0.5,
        active_handle_opacity: 0.8,
        interact_handle_opacity: 1.0,
        ..Default::default()
    };
    use egui::TextStyle::*;
    style
        .text_styles
        .insert(Heading, FontId::proportional(25.0));
    style.text_styles.insert(Body, FontId::proportional(14.5));
    style
        .text_styles
        .insert(Button, FontId::proportional(14.0));
    style
        .text_styles
        .insert(Small, FontId::proportional(12.0));
    style
        .text_styles
        .insert(Monospace, FontId::monospace(12.5));
    ctx.set_style(style);
}

/// The original entry point, kept for any caller that has no brand yet.
pub fn card_frame() -> Frame {
    Frame::none()
        .fill(card())
        .stroke(Stroke::new(1.0_f32, line()))
        .rounding(Rounding::same(16.0))
        .inner_margin(Margin::same(16.0))
}

pub fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    let fg = readable_on_bg(fg, bg);
    Frame::none()
        .fill(bg)
        .rounding(Rounding::same(999.0))
        .inner_margin(Margin::symmetric(9.0, 4.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(fg).strong());
        })
        .response
}

pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    let width = ui.available_width();
    ui.add_sized(
        [width, 40.0],
        egui::Button::new(RichText::new(text).size(14.5).color(on_primary()).strong())
            .fill(primary())
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(11.0)),
    )
}

pub fn primary_button_sized(ui: &mut Ui, text: &str, width: f32) -> Response {
    ui.add_sized(
        [width, 38.0],
        egui::Button::new(RichText::new(text).size(14.0).color(on_primary()).strong())
            .fill(primary())
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(10.0)),
    )
}

/// The red button for the one thing that must never be missed: an injury call
/// and the emergency dial. It is the same size and weight as the green primary
/// button so the desk can hit it without looking.
pub fn danger_button(ui: &mut Ui, text: &str) -> Response {
    let width = ui.available_width();
    danger_button_sized(ui, text, width)
}

pub fn danger_button_sized(ui: &mut Ui, text: &str, width: f32) -> Response {
    ui.add_sized(
        [width, 40.0],
        egui::Button::new(RichText::new(text).size(14.5).color(Color32::WHITE).strong())
            .fill(RED)
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(11.0)),
    )
}

pub fn ghost_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.5).color(primary()))
            .fill(card())
            .stroke(Stroke::new(1.0_f32, primary_line()))
            .rounding(Rounding::same(10.0)),
    )
}

pub fn small_button(ui: &mut Ui, text: &str, fg: Color32) -> Response {
    let fg = accent_tone(fg);
    ui.add(
        egui::Button::new(RichText::new(text).size(12.5).color(fg).strong())
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0_f32, line()))
            .rounding(Rounding::same(9.0)),
    )
}

/// A compact button for dense desk rows.
pub fn tiny_button(ui: &mut Ui, text: &str, fg: Color32) -> Response {
    let fg = accent_tone(fg);
    ui.add(
        egui::Button::new(RichText::new(text).size(11.5).color(fg).strong())
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0_f32, line()))
            .rounding(Rounding::same(8.0))
            .min_size(Vec2::new(0.0, 25.0)),
    )
}

/// A single-line find box for long coach, class and booking lists. The hint
/// tells the person what can be typed; the box never changes any saved data.
pub fn search_box(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    ui.add_sized(
        [width, 32.0],
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .margin(Margin::symmetric(9.0, 6.0)),
    )
}

pub fn chip(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let (fg, bg, stroke) = if selected {
        (on_primary(), primary(), primary())
    } else {
        (ink(), card(), line())
    };
    ui.add(
        egui::Button::new(RichText::new(text).size(12.5).color(fg).strong())
            .fill(bg)
            .stroke(Stroke::new(1.0_f32, stroke))
            .rounding(Rounding::same(9.0))
            .min_size(Vec2::new(0.0, 30.0)),
    )
}

/// A top-level hub row. Hubs group the many desk screens into a handful of
/// plain areas, so a new coach sees "Today", "Schedule" and "Lobby wall"
/// instead of nineteen flat links. The active hub is filled green; its
/// sub-tabs are drawn indented below it by `sub_nav_item`.
pub fn hub_item(ui: &mut Ui, label: &str, badge: Option<usize>, selected: bool) -> Response {
    let height = 33.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let bg = if selected {
        primary()
    } else if resp.hovered() {
        primary_soft()
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, Rounding::same(11.0), bg);
    let fg = if selected { on_primary() } else { ink() };
    ui.painter().text(
        rect.left_center() + Vec2::new(13.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.8),
        fg,
    );
    if let Some(n) = badge {
        if n > 0 {
            let text = n.to_string();
            let galley = ui.painter().layout_no_wrap(
                text,
                FontId::proportional(11.5),
                if selected { primary() } else { on_primary() },
            );
            let w = galley.size().x + 12.0;
            let badge_rect = egui::Rect::from_center_size(
                egui::pos2(rect.right() - 14.0 - w / 2.0, rect.center().y),
                Vec2::new(w, 19.0),
            );
            ui.painter().rect_filled(
                badge_rect,
                Rounding::same(999.0),
                if selected { on_primary() } else { primary() },
            );
            ui.painter().galley(
                badge_rect.center() - galley.size() / 2.0,
                galley,
                if selected { primary() } else { on_primary() },
            );
        }
    }
    resp
}

/// One sub-tab inside the open hub is drawn as a horizontal chip by the app,
/// so it reads as part of the area without adding another sidebar link.
pub fn avatar(ui: &mut Ui, initials: &str, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter().circle_filled(rect.center(), size / 2.0, color);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        initials,
        FontId::proportional(size * 0.36),
        WHITE,
    );
}

pub fn picture(ui: &mut Ui, texture: &egui::TextureHandle, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(14.0), Color32::WHITE);
    let inner = rect.shrink(6.0);
    let tsize = texture.size_vec2();
    let side = tsize.x.min(tsize.y).max(1.0);
    let u = (tsize.x - side) / 2.0 / tsize.x;
    let v = (tsize.y - side) / 2.0 / tsize.y;
    let uv = egui::Rect::from_min_max(egui::pos2(u, v), egui::pos2(1.0 - u, 1.0 - v));
    ui.painter()
        .image(texture.id(), inner, uv, Color32::WHITE);
    ui.painter()
        .rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0_f32, line()));
    resp
}

/// Draws a picture inside a fixed box without cropping it. Used for gym flyers,
/// which are often portrait posters rather than squares.
pub fn picture_fit(ui: &mut Ui, texture: &egui::TextureHandle, size: Vec2) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(12.0), Color32::WHITE);
    let inner = rect.shrink(5.0);
    let tsize = texture.size_vec2();
    if tsize.x > 0.0 && tsize.y > 0.0 {
        let scale = (inner.width() / tsize.x).min(inner.height() / tsize.y);
        let draw = Vec2::new(tsize.x * scale, tsize.y * scale);
        let image_rect = egui::Rect::from_center_size(inner.center(), draw);
        ui.painter().image(
            texture.id(),
            image_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    ui.painter()
        .rect_stroke(rect, Rounding::same(12.0), Stroke::new(1.0_f32, line()));
    resp
}

/// Draws a picture filling a fixed box, cropping the overflow. Used for the
/// narrow wall thumbnails, where a letterboxed photo would leave a tall white
/// gap inside an otherwise busy card.
pub fn picture_cover(ui: &mut Ui, texture: &egui::TextureHandle, size: Vec2) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(12.0), Color32::WHITE);
    let inner = rect.shrink(5.0);
    let tsize = texture.size_vec2();
    if tsize.x > 0.0 && tsize.y > 0.0 {
        let scale = (inner.width() / tsize.x).max(inner.height() / tsize.y);
        let draw = Vec2::new(tsize.x * scale, tsize.y * scale);
        let image_rect = egui::Rect::from_center_size(inner.center(), draw);
        ui.painter().with_clip_rect(inner).image(
            texture.id(),
            image_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    ui.painter()
        .rect_stroke(rect, Rounding::same(12.0), Stroke::new(1.0_f32, line()));
    resp
}

pub fn qr(ui: &mut Ui, text: &str, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(14.0), Color32::WHITE);
    ui.painter()
        .rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0_f32, line()));
    if let Ok(code) = qrcode::QrCode::new(text.as_bytes()) {
        let colors = code.to_colors();
        let modules = code.width();
        let quiet = 4usize;
        let total = modules + quiet * 2;
        let cell = (size - 16.0) / total as f32;
        let origin = rect.min + Vec2::splat(8.0 + quiet as f32 * cell);
        let ink = Color32::from_rgb(20, 33, 27);
        for (index, color) in colors.iter().enumerate() {
            if *color == qrcode::Color::Dark {
                let x = index % modules;
                let y = index / modules;
                let min = origin + Vec2::new(x as f32 * cell, y as f32 * cell);
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(min, Vec2::splat(cell + 0.35)),
                    Rounding::ZERO,
                    ink,
                );
            }
        }
    } else {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Could not draw code",
            FontId::proportional(12.0),
            MUTED,
        );
    }
    resp
}

pub fn divider(ui: &mut Ui) {
    ui.add_space(2.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::ZERO, line());
    ui.add_space(2.0);
}

pub fn initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace() {
        if let Some(ch) = word.chars().next() {
            if out.len() < 2 {
                out.push(ch.to_ascii_uppercase());
            }
        }
    }
    if out.is_empty() {
        out.push('C');
    }
    out
}

pub fn stat_card(ui: &mut Ui, label: &str, value: &str, tint: Color32) {
    let tint = accent_tone(tint);
    card_frame()
        .inner_margin(Margin::symmetric(14.0, 12.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical(|ui| {
                ui.label(RichText::new(label).size(11.5).color(muted()).strong());
                ui.add_space(2.0);
                ui.label(RichText::new(value).size(20.0).color(tint).strong());
            });
        });
}

/// A summary card that is also a button. The whole card is the click target,
/// so the day hub's totals can jump to their tab without a tiny link.
pub fn stat_card_clickable(
    ui: &mut Ui,
    label: &str,
    value: &str,
    hint: &str,
    tint: Color32,
    selected: bool,
) -> Response {
    let fill = if selected { primary_soft() } else { card() };
    let stroke = if selected { primary_line() } else { line() };
    let tint = accent_tone(tint);
    let panel = Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, stroke))
        .rounding(Rounding::same(13.0))
        .inner_margin(Margin::symmetric(10.0, 7.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new(label).size(10.0).color(muted()).strong());
            ui.label(RichText::new(value).size(17.0).color(tint).strong());
            ui.label(RichText::new(hint).size(9.0).color(faint()));
        });
    ui.interact(
        panel.response.rect,
        ui.id().with(("stat-click", label, hint)),
        Sense::click(),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}
