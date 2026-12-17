//! 界面公共部分：中文字体、配色、主题与现代化小组件。

pub mod accounts;
pub mod logs;
pub mod settings;

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Frame, Margin, RichText, Shadow, Stroke, Ui, Vec2,
};

use wb_switch_core::modules::variant::Variant;

/// 强调色（蓝）。
pub const ACCENT: Color32 = Color32::from_rgb(0x3B, 0x82, 0xF6);
/// 强调色悬停。
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x2F, 0x6F, 0xE8);
/// 强调色按下。
pub const ACCENT_ACTIVE: Color32 = Color32::from_rgb(0x25, 0x5B, 0xCC);
pub const OK: Color32 = Color32::from_rgb(0x16, 0xA3, 0x4A);
pub const WARN: Color32 = Color32::from_rgb(0xD9, 0x77, 0x06);
pub const DANGER: Color32 = Color32::from_rgb(0xDC, 0x26, 0x26);

/// 原创图标的 128x128 RGBA 原始像素（与 `assets/icon.png` 同源，由 `scripts/make_icon.py` 生成）。
pub const ICON_RGBA: &[u8] = include_bytes!("../../assets/icon-128.rgba");
/// 图标边长（像素）。
pub const ICON_SIZE: u32 = 128;

/// 一套界面配色（浅色 / 深色各一份）。
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// 窗口背景。
    pub bg: Color32,
    /// 卡片 / 面板表面。
    pub surface: Color32,
    /// 次级表面（banner 内块、输入框）。
    pub surface_alt: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub control_bg: Color32,
    pub control_hover: Color32,
    pub control_active: Color32,
    /// 选中态浅色底（导航、tab）。
    pub accent_soft: Color32,
    pub shadow: Color32,
}

impl Palette {
    pub fn light() -> Self {
        Self {
            dark: false,
            bg: Color32::from_rgb(0xF2, 0xF4, 0xF8),
            surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            surface_alt: Color32::from_rgb(0xF6, 0xF8, 0xFC),
            border: Color32::from_rgb(0xE3, 0xE8, 0xF0),
            border_strong: Color32::from_rgb(0xCB, 0xD5, 0xE1),
            text: Color32::from_rgb(0x0F, 0x17, 0x2A),
            muted: Color32::from_rgb(0x64, 0x74, 0x8B),
            faint: Color32::from_rgb(0x94, 0xA3, 0xB8),
            control_bg: Color32::from_rgb(0xEE, 0xF2, 0xF7),
            control_hover: Color32::from_rgb(0xE2, 0xE8, 0xF0),
            control_active: Color32::from_rgb(0xDB, 0xE6, 0xFA),
            accent_soft: Color32::from_rgb(0xE3, 0xEC, 0xFD),
            shadow: Color32::from_rgba_premultiplied(15, 23, 42, 20),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            bg: Color32::from_rgb(0x0E, 0x11, 0x17),
            surface: Color32::from_rgb(0x16, 0x1A, 0x23),
            surface_alt: Color32::from_rgb(0x1C, 0x21, 0x2D),
            border: Color32::from_rgb(0x26, 0x2C, 0x3A),
            border_strong: Color32::from_rgb(0x38, 0x41, 0x54),
            text: Color32::from_rgb(0xE6, 0xEA, 0xF2),
            muted: Color32::from_rgb(0x98, 0xA2, 0xB3),
            faint: Color32::from_rgb(0x6B, 0x75, 0x88),
            control_bg: Color32::from_rgb(0x1F, 0x25, 0x32),
            control_hover: Color32::from_rgb(0x2A, 0x31, 0x42),
            control_active: Color32::from_rgb(0x1E, 0x3A, 0x5F),
            accent_soft: Color32::from_rgb(0x1D, 0x2B, 0x4A),
            shadow: Color32::from_rgba_premultiplied(0, 0, 0, 90),
        }
    }

    pub fn for_ui(ui: &Ui) -> Self {
        if ui.visuals().dark_mode {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

/// 当前主题配色（供顶栏 / 底栏 / 弹窗等不持有 `Ui` 的地方使用）。
pub fn palette(ctx: &egui::Context) -> Palette {
    if ctx.theme() == egui::Theme::Dark {
        Palette::dark()
    } else {
        Palette::light()
    }
}

/// 载入系统中文字体；egui 自带字体不含 CJK，不载入会整屏方框。
pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut loaded = false;

    for (name, path) in font_candidates() {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        fonts
            .font_data
            .insert(name.to_string(), egui::FontData::from_owned(bytes).into());
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, name.to_string());
        }
        loaded = true;
        break;
    }

    if loaded {
        ctx.set_fonts(fonts);
    }
}

fn font_candidates() -> Vec<(&'static str, String)> {
    let mut paths: Vec<(&'static str, String)> = Vec::new();

    #[cfg(target_os = "windows")]
    {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
        for file in [
            "msyh.ttc",
            "msyh.ttf",
            "simhei.ttf",
            "simsun.ttc",
            "Deng.ttf",
        ] {
            paths.push(("cjk", format!("{windir}\\Fonts\\{file}")));
        }
    }

    #[cfg(target_os = "macos")]
    {
        for file in [
            "/System/Library/Fonts/PingFang.ttc",
            "/System/Library/Fonts/STHeiti Light.ttc",
            "/Library/Fonts/Arial Unicode.ttf",
        ] {
            paths.push(("cjk", file.to_string()));
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        for file in [
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        ] {
            paths.push(("cjk", file.to_string()));
        }
    }

    paths
}

/// 应用两套主题的视觉与间距。
///
/// 只改 style（`style_mut_of`），不调用 `set_visuals`：后者会把主题偏好钉死成某一档，
/// 让「跟随系统」失效。
pub fn apply_theme(ctx: &egui::Context) {
    for (theme, p) in [
        (egui::Theme::Light, Palette::light()),
        (egui::Theme::Dark, Palette::dark()),
    ] {
        ctx.style_mut_of(theme, |style| {
            style.spacing.item_spacing = egui::vec2(10.0, 8.0);
            style.spacing.button_padding = egui::vec2(14.0, 6.0);
            style.spacing.interact_size.y = 30.0;
            style.spacing.window_margin = Margin::same(18);
            style.spacing.menu_margin = Margin::same(6);
            style.spacing.scroll.floating = true;
            style.spacing.scroll.bar_width = 8.0;

            let v = &mut style.visuals;
            v.dark_mode = p.dark;
            v.panel_fill = p.bg;
            v.window_fill = p.surface;
            v.window_stroke = Stroke::new(1.0_f32, p.border);
            v.window_corner_radius = CornerRadius::same(16);
            v.window_shadow = Shadow {
                offset: [0, 10],
                blur: 32,
                spread: 0,
                color: p.shadow,
            };
            v.menu_corner_radius = CornerRadius::same(10);
            v.popup_shadow = Shadow {
                offset: [0, 6],
                blur: 22,
                spread: 0,
                color: p.shadow,
            };
            v.extreme_bg_color = p.surface_alt;
            v.faint_bg_color = p.surface_alt;
            v.override_text_color = Some(p.text);
            v.hyperlink_color = ACCENT;
            v.selection.bg_fill = p.accent_soft;
            v.selection.stroke = Stroke::new(1.0_f32, ACCENT);

            v.widgets.noninteractive.bg_fill = p.surface;
            v.widgets.noninteractive.weak_bg_fill = p.surface;
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
            v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
            v.widgets.noninteractive.corner_radius = CornerRadius::same(10);

            v.widgets.inactive.bg_fill = p.control_bg;
            v.widgets.inactive.weak_bg_fill = p.control_bg;
            v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
            v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
            v.widgets.inactive.corner_radius = CornerRadius::same(9);

            v.widgets.hovered.bg_fill = p.control_hover;
            v.widgets.hovered.weak_bg_fill = p.control_hover;
            v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
            v.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, p.text);
            v.widgets.hovered.corner_radius = CornerRadius::same(9);
            v.widgets.hovered.expansion = 0.0;

            v.widgets.active.bg_fill = p.control_active;
            v.widgets.active.weak_bg_fill = p.control_active;
            v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
            v.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.text);
            v.widgets.active.corner_radius = CornerRadius::same(9);
            v.widgets.active.expansion = 0.0;

            v.widgets.open.bg_fill = p.control_hover;
            v.widgets.open.weak_bg_fill = p.control_hover;
            v.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
            v.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text);
            v.widgets.open.corner_radius = CornerRadius::same(9);
        });
    }
}

/// 半透明色底（药丸、提示条用）。
pub fn soft(color: Color32, p: Palette) -> Color32 {
    let alpha = if p.dark { 56 } else { 28 };
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// 深色主题下提亮前景色，保证药丸 / 状态文字在深底上的对比度。
pub fn readable(color: Color32, p: Palette) -> Color32 {
    if !p.dark {
        return color;
    }
    if color == OK {
        Color32::from_rgb(0x4A, 0xDE, 0x80)
    } else if color == WARN {
        Color32::from_rgb(0xFB, 0xBF, 0x24)
    } else if color == DANGER {
        Color32::from_rgb(0xF8, 0x71, 0x71)
    } else if color == ACCENT {
        Color32::from_rgb(0x60, 0xA5, 0xFA)
    } else {
        color
    }
}

/// 圆角卡片边框。
pub fn card(p: Palette) -> Frame {
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(14.0)
        .inner_margin(Margin::symmetric(16, 14))
}

/// 药丸徽标。
pub fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> egui::Response {
    let p = Palette::for_ui(ui);
    let fg = readable(fg, p);
    Frame::new()
        .fill(bg)
        .corner_radius(999.0)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        })
        .response
}

/// 档位药丸。
pub fn variant_badge(ui: &mut Ui, p: Palette, variant: Variant) {
    let fg = match (variant, p.dark) {
        (Variant::Cn, false) => Color32::from_rgb(0xE1, 0x1D, 0x48),
        (Variant::Cn, true) => Color32::from_rgb(0xFB, 0x71, 0x85),
        (Variant::Ai, false) => Color32::from_rgb(0x25, 0x63, 0xEB),
        (Variant::Ai, true) => Color32::from_rgb(0x60, 0xA5, 0xFA),
    };
    pill(ui, variant.label(), fg, soft(fg, p));
}

/// 圆形头像：取标题首字符，按 key 稳定选色。
pub fn avatar(ui: &mut Ui, label: &str, key: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let colors = [
        Color32::from_rgb(0x3B, 0x82, 0xF6),
        Color32::from_rgb(0x8B, 0x5C, 0xF6),
        Color32::from_rgb(0xEC, 0x48, 0x99),
        Color32::from_rgb(0xF5, 0x9E, 0x0B),
        Color32::from_rgb(0x10, 0xB9, 0x81),
        Color32::from_rgb(0x06, 0xB6, 0xD4),
    ];
    let hash = key.bytes().fold(0u32, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as u32)
    });
    let color = colors[(hash as usize) % colors.len()];
    let ch = label
        .chars()
        .next()
        .map(|c| c.to_uppercase().next().unwrap_or('?'))
        .unwrap_or('?');
    let painter = ui.painter();
    painter.circle_filled(rect.center(), size / 2.0, color);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        ch,
        FontId::proportional(size * 0.44),
        Color32::WHITE,
    );
}

/// 主按钮：填充强调色，悬停 / 按下有层次。
pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool) -> egui::Response {
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        v.widgets.inactive.weak_bg_fill = ACCENT;
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.hovered.weak_bg_fill = ACCENT_HOVER;
        v.widgets.hovered.bg_stroke = Stroke::NONE;
        v.widgets.active.weak_bg_fill = ACCENT_ACTIVE;
        v.widgets.active.bg_stroke = Stroke::NONE;
        ui.add_enabled(
            enabled,
            egui::Button::new(
                RichText::new(text)
                    .size(13.5)
                    .strong()
                    .color(Color32::WHITE),
            )
            .min_size(Vec2::new(76.0, 32.0)),
        )
    })
    .inner
}

/// 次级按钮：浅底圆角描边。
pub fn ghost_button(ui: &mut Ui, text: &str) -> egui::Response {
    let p = Palette::for_ui(ui);
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        v.widgets.inactive.weak_bg_fill = p.control_bg;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
        v.widgets.hovered.weak_bg_fill = p.control_hover;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
        v.widgets.active.weak_bg_fill = p.control_active;
        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
        ui.add(
            egui::Button::new(RichText::new(text).size(13.0).color(p.text))
                .min_size(Vec2::new(0.0, 30.0)),
        )
    })
    .inner
}

/// 顶栏导航标签（分段式）。
pub fn nav_tab(ui: &mut Ui, p: Palette, selected: bool, label: &str) -> egui::Response {
    let text_color = if selected {
        readable(ACCENT, p)
    } else {
        p.muted
    };
    let button = egui::Button::new(RichText::new(label).size(14.0).strong().color(text_color))
        .fill(if selected {
            p.accent_soft
        } else {
            Color32::TRANSPARENT
        })
        .stroke(Stroke::NONE)
        .corner_radius(9.0)
        .min_size(Vec2::new(62.0, 32.0));
    ui.add(button)
}

/// 一行「键：值」。
pub fn kv(ui: &mut Ui, key: &str, value: &str) {
    let p = Palette::for_ui(ui);
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).size(11.5).color(p.faint));
        ui.label(RichText::new(value).size(12.0).color(p.muted));
    });
}

/// 到期紧迫程度对应的颜色。
pub fn expiry_color(days: Option<i64>, p: Palette) -> Color32 {
    match days {
        Some(days) if days < 0 => DANGER,
        Some(0..=7) => WARN,
        Some(_) => OK,
        None => p.muted,
    }
}

/// 到期信息药丸。
pub fn expiry_chip(ui: &mut Ui, expires_at: Option<i64>) {
    let p = Palette::for_ui(ui);
    let (text, days) = wb_switch_core::modules::config::expiry_text(expires_at);
    let fg = expiry_color(days, p);
    pill(ui, &text, fg, soft(fg, p));
}
