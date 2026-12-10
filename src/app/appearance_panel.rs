//! The appearance panel: tune the look beside the live document.
//!
//! A profile is a custom theme file. Built-in themes are read-only presets, so
//! the first change made on one forks it into a new profile; later changes
//! update that same file.

use super::*;
use markion::load_theme_definition;

pub(super) const APPEARANCE_PANEL_WIDTH: f32 = 290.;

/// Presets offered at the top of the panel; every theme stays available in
/// Preferences.
const LIGHT_PRESETS: [&str; 10] = [
    "Read Light",
    "Typora Light",
    "GitHub Light",
    "Catppuccin Latte",
    "Solarized Light",
    "Gruvbox Light",
    "One Light",
    "Tokyo Night Light",
    "Sepia",
    "Paper",
];

const DARK_PRESETS: [&str; 11] = [
    "Read Dark",
    "Typora Dark",
    "GitHub Dark",
    "Catppuccin Mocha",
    "Dracula",
    "Nord",
    "Gruvbox Dark",
    "One Dark",
    "Tokyo Night",
    "Solarized Dark",
    "Ink",
];

const TEXT_FONTS: [&str; 12] = [
    "Adwaita Sans",
    "Inter",
    "IBM Plex Sans",
    "Open Sans",
    "Noto Sans",
    "Source Sans 3",
    "Roboto",
    "Ubuntu",
    "SF Pro Text",
    "Segoe UI",
    "Noto Serif",
    "Georgia",
];

const CODE_FONTS: [&str; 8] = [
    "Noto Sans Mono",
    "JetBrains Mono",
    "Fira Code",
    "Source Code Pro",
    "DejaVu Sans Mono",
    "Ubuntu Mono",
    "Cascadia Code",
    "Consolas",
];

pub(super) fn appearance_panel_label(language: Language) -> &'static str {
    if language == Language::Vi {
        "Tinh chỉnh giao diện…"
    } else {
        "Customize appearance…"
    }
}

fn is_builtin_theme(name: &str) -> bool {
    builtin_theme_definitions()
        .iter()
        .any(|theme| theme.name.eq_ignore_ascii_case(name))
}

/// A name no built-in or custom theme uses: built-ins shadow custom themes, so
/// a clash would silently show the preset instead of the profile.
pub(super) fn unique_profile_name(
    base: &str,
    suffix: &str,
    custom_themes: &[ThemeDefinition],
) -> String {
    let taken = |name: &str| {
        is_builtin_theme(name)
            || custom_themes
                .iter()
                .any(|theme| theme.name.eq_ignore_ascii_case(name))
    };
    let first = format!("{base} ({suffix})");
    if !taken(&first) {
        return first;
    }
    (2..)
        .map(|number| format!("{base} ({suffix} {number})"))
        .find(|name| !taken(name))
        .expect("an unused number exists")
}

fn free_profile_path(dir: &Path, name: &str) -> PathBuf {
    let stem: String = name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let mut path = dir.join(format!("{stem}.toml"));
    let mut number = 2;
    while path.exists() {
        path = dir.join(format!("{stem}-{number}.toml"));
        number += 1;
    }
    path
}

/// The next entry after `current` in `choices`, where `None` (follow the
/// preference or default) sits between the last and first families.
pub(super) fn cycle_font(choices: &[&str], current: Option<&str>, forward: bool) -> Option<String> {
    let count = choices.len() + 1;
    let index = current
        .and_then(|name| choices.iter().position(|choice| *choice == name))
        .map_or(0, |index| index + 1);
    let next = if forward {
        (index + 1) % count
    } else {
        (index + count - 1) % count
    };
    (next > 0).then(|| choices[next - 1].to_string())
}

fn stepped(value: f32, step: f32, min: f32, max: f32) -> f32 {
    (((value + step) * 100.).round() / 100.).clamp(min, max)
}

impl MarkionApp {
    pub(super) fn toggle_appearance_panel(&mut self, cx: &mut Context<Self>) {
        self.appearance_panel_open = !self.appearance_panel_open;
        if self.appearance_panel_open {
            self.custom_themes = list_theme_definitions(&self.themes_dir).unwrap_or_default();
            self.installed_font_names = cx.text_system().all_font_names();
            self.preferences_panel_open = false;
        }
        self.active_menu = None;
        cx.notify();
    }

    fn profile_path(&self, name: &str) -> Option<PathBuf> {
        fs::read_dir(&self.themes_dir)
            .ok()?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("toml"))
            .find(|path| load_theme_definition(path).is_ok_and(|theme| theme.name == name))
    }

    /// Applies `change` to the active profile, forking a preset first.
    pub(super) fn edit_profile(
        &mut self,
        change: impl FnOnce(&mut ThemeDefinition),
        cx: &mut Context<Self>,
    ) {
        let mut theme = self.active_theme_definition();
        let before = theme.clone();
        change(&mut theme);
        if theme == before {
            return;
        }
        let existing = (!is_builtin_theme(&theme.name))
            .then(|| self.profile_path(&theme.name))
            .flatten();
        let path = existing.unwrap_or_else(|| {
            if is_builtin_theme(&theme.name) {
                let suffix = if self.language == Language::Vi {
                    "riêng"
                } else {
                    "custom"
                };
                theme.name = unique_profile_name(&theme.name, suffix, &self.custom_themes);
            }
            free_profile_path(&self.themes_dir, &theme.name)
        });
        if let Err(err) = save_theme_definition(&path, &theme) {
            self.status = err.to_string().into();
            cx.notify();
            return;
        }
        let name = theme.name.clone();
        match self.custom_themes.iter_mut().find(|t| t.name == name) {
            Some(slot) => *slot = theme,
            None => self.custom_themes.push(theme),
        }
        self.apply_theme_by_name(&name, cx);
    }

    pub(super) fn delete_active_profile(&mut self, cx: &mut Context<Self>) {
        let name = self.selected_theme_name.clone();
        if is_builtin_theme(&name) {
            return;
        }
        let Some(path) = self.profile_path(&name) else {
            return;
        };
        if let Err(err) = fs::remove_file(path) {
            self.status = err.to_string().into();
            cx.notify();
            return;
        }
        self.custom_themes.retain(|theme| theme.name != name);
        let base = builtin_theme_definitions()
            .into_iter()
            .map(|theme| theme.name)
            .filter(|preset| name.starts_with(preset.as_str()))
            .max_by_key(String::len)
            .unwrap_or_else(|| AppTheme::Paper.name().to_string());
        self.apply_theme_by_name(&base, cx);
    }

    /// Sets a profile font. It wins over the Preferences choice while this
    /// profile is active, and leaves that choice untouched for other themes.
    pub(super) fn set_profile_font(
        &mut self,
        slot: FontSlot,
        family: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.edit_profile(
            |theme| {
                theme.fonts.pinned = true;
                *match slot {
                    FontSlot::Editor => &mut theme.fonts.editor,
                    FontSlot::Rendered => &mut theme.fonts.rendered,
                    FontSlot::Code => &mut theme.fonts.code,
                    FontSlot::Interface => &mut theme.fonts.interface,
                } = family;
            },
            cx,
        );
    }

    fn set_heading_size(&mut self, step: f32, cx: &mut Context<Self>) {
        let metrics = self.typography_metrics();
        let body = metrics.rendered_font_size;
        let current = metrics.heading_font_size(2) / body;
        let factor = stepped(current, step, 1.0, 2.2) / current;
        let scale =
            [1, 2, 3, 4, 5, 6].map(|level| metrics.heading_font_size(level) / body * factor);
        self.edit_profile(|theme| theme.typography.heading_scale = Some(scale), cx);
    }
}

fn section_title(label: &'static str, palette: ThemePalette) -> Div {
    div()
        .mt_3()
        .mb_1()
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD)
        .text_color(palette.muted)
        .child(label)
}

fn chip(
    name: String,
    active: bool,
    palette: ThemePalette,
    cx: &mut Context<MarkionApp>,
) -> Stateful<Div> {
    let target = name.clone();
    div()
        .id(SharedString::from(format!("appearance-profile:{name}")))
        .px_2()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(if active {
            palette.active_text
        } else {
            palette.border
        })
        .when(active, |chip| chip.bg(palette.active_bg))
        .text_color(if active {
            palette.active_text
        } else {
            palette.text
        })
        .cursor_pointer()
        .hover(move |style| style.bg(palette.active_bg))
        .child(name)
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(move |app, _: &MouseUpEvent, _, cx| {
                app.apply_theme_by_name(&target, cx);
            }),
        )
}

fn arrow(
    id: SharedString,
    label: &'static str,
    palette: ThemePalette,
    cx: &mut Context<MarkionApp>,
    press: impl Fn(&mut MarkionApp, &mut Context<MarkionApp>) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(24.))
        .h(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .border_1()
        .border_color(palette.border)
        .cursor_pointer()
        .hover(move |style| style.bg(palette.active_bg))
        .child(label)
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(move |app, _: &MouseUpEvent, _, cx| press(app, cx)),
        )
}

/// `label   ‹ value ›`
fn stepper(
    key: &'static str,
    label: &'static str,
    value: String,
    palette: ThemePalette,
    cx: &mut Context<MarkionApp>,
    down: impl Fn(&mut MarkionApp, &mut Context<MarkionApp>) + 'static,
    up: impl Fn(&mut MarkionApp, &mut Context<MarkionApp>) + 'static,
) -> Div {
    div()
        .w_full()
        .py(px(3.))
        .flex()
        .items_center()
        .gap_1()
        .child(div().flex_1().min_w_0().child(label))
        .child(arrow(
            format!("appearance-{key}-down").into(),
            "‹",
            palette,
            cx,
            down,
        ))
        .child(
            div()
                .w(px(104.))
                .flex_none()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_center()
                .child(value),
        )
        .child(arrow(
            format!("appearance-{key}-up").into(),
            "›",
            palette,
            cx,
            up,
        ))
}

fn toggle(
    key: &'static str,
    label: &'static str,
    on: bool,
    palette: ThemePalette,
    cx: &mut Context<MarkionApp>,
    flip: impl Fn(&mut ThemeTypography) + 'static,
) -> Stateful<Div> {
    div()
        .id(key)
        .w_full()
        .py(px(3.))
        .flex()
        .items_center()
        .justify_between()
        .cursor_pointer()
        .child(label)
        .child(
            div()
                .w(px(34.))
                .h(px(18.))
                .p(px(2.))
                .flex()
                .rounded_full()
                .bg(if on {
                    palette.active_text
                } else {
                    palette.border
                })
                .when(on, |track| track.justify_end())
                .child(div().size(px(14.)).rounded_full().bg(palette.surface_bg)),
        )
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(move |app, _: &MouseUpEvent, _, cx| {
                app.edit_profile(|theme| flip(&mut theme.typography), cx);
            }),
        )
}

pub(super) fn appearance_panel_view(
    app: &MarkionApp,
    cx: &mut Context<MarkionApp>,
) -> Stateful<Div> {
    let palette = app.palette();
    let vi = app.language == Language::Vi;
    let say = move |vietnamese: &'static str, english: &'static str| {
        if vi { vietnamese } else { english }
    };
    let theme = app.active_theme_definition();
    let metrics = app.typography_metrics();
    let sidebar = app.sidebar_style();
    let active = app.selected_theme_name.clone();
    let is_profile = !is_builtin_theme(&active);

    let preset_row = |names: &[&str], cx: &mut Context<MarkionApp>| {
        let mut row = div().flex().flex_wrap().gap_1();
        for name in names {
            row = row.child(chip(name.to_string(), active == *name, palette, cx));
        }
        row
    };
    let light = preset_row(&LIGHT_PRESETS, cx);
    let dark = preset_row(&DARK_PRESETS, cx);
    let mut profiles = div().flex().flex_wrap().gap_1();
    for custom in &app.custom_themes {
        if !is_builtin_theme(&custom.name) {
            let selected = active == custom.name;
            profiles = profiles.child(chip(custom.name.clone(), selected, palette, cx));
        }
    }

    let mut fonts = div().flex().flex_col();
    for (key, label, slot, current, choices) in [
        (
            "interface-font",
            say("Sidebar, menu", "Sidebar and menus"),
            FontSlot::Interface,
            theme.fonts.interface.clone(),
            &TEXT_FONTS[..],
        ),
        (
            "document-font",
            say("Nội dung", "Document"),
            FontSlot::Rendered,
            theme.fonts.rendered.clone(),
            &TEXT_FONTS[..],
        ),
        (
            "code-font",
            say("Mã", "Code"),
            FontSlot::Code,
            theme.fonts.code.clone(),
            &CODE_FONTS[..],
        ),
    ] {
        let installed: Vec<&'static str> = choices
            .iter()
            .copied()
            .filter(|family| app.installed_font_names.iter().any(|name| name == family))
            .collect();
        // Show what is on screen, even before the profile names a font.
        let shown = current
            .clone()
            .unwrap_or_else(|| slot.select(&app.resolved_font_families).to_string());
        let shown = if shown == SYSTEM_UI_FONT_FAMILY {
            say("Mặc định", "Default").to_string()
        } else {
            shown
        };
        let on_screen = slot.select(&app.resolved_font_families).to_string();
        let down = (installed.clone(), on_screen.clone());
        let up = (installed, on_screen);
        fonts = fonts.child(stepper(
            key,
            label,
            shown,
            palette,
            cx,
            move |app, cx| {
                let family = cycle_font(&down.0, Some(&down.1), false);
                app.set_profile_font(slot, family, cx);
            },
            move |app, cx| {
                let family = cycle_font(&up.0, Some(&up.1), true);
                app.set_profile_font(slot, family, cx);
            },
        ));
    }

    let sidebar_size = sidebar.font_size;
    let body = metrics.rendered_font_size;
    let line = metrics.paragraph_line_height / body / metrics.line_spacing_scale;
    let heading = metrics.heading_font_size(2) / body;
    let space = theme.typography.heading_space;
    let code = metrics.code_font_size / body;
    let rendered_size = app.rendered_font_size;

    let set_sidebar = move |step: f32| {
        move |app: &mut MarkionApp, cx: &mut Context<MarkionApp>| {
            let size = stepped(sidebar_size, step, 10., 20.);
            app.edit_profile(|theme| theme.typography.sidebar_size = Some(size), cx);
        }
    };
    let set_line = move |step: f32| {
        move |app: &mut MarkionApp, cx: &mut Context<MarkionApp>| {
            let ratio = stepped(line, step, 1.2, 2.2);
            app.edit_profile(|theme| theme.typography.body_line_height = Some(ratio), cx);
        }
    };
    let set_space = move |step: f32| {
        move |app: &mut MarkionApp, cx: &mut Context<MarkionApp>| {
            let ratio = stepped(space.unwrap_or(0.5), step, 0.25, 3.);
            app.edit_profile(|theme| theme.typography.heading_space = Some(ratio), cx);
        }
    };
    let set_code = move |step: f32| {
        move |app: &mut MarkionApp, cx: &mut Context<MarkionApp>| {
            let ratio = stepped(code, step, 0.7, 1.1);
            // An explicit code size preference would hide the profile value.
            app.clear_code_font_size(cx);
            app.edit_profile(|theme| theme.typography.code_scale = Some(ratio), cx);
        }
    };

    div()
        .id("appearance-panel")
        .debug_selector(|| "appearance-panel".to_string())
        .w(px(APPEARANCE_PANEL_WIDTH))
        .flex_shrink_0()
        .min_h_0()
        .overflow_y_scroll()
        .p_3()
        .border_l_1()
        .border_color(palette.border)
        .bg(palette.panel_bg)
        .text_size(px(12.))
        .text_color(palette.text)
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::BOLD)
                        .child(say("Tinh chỉnh giao diện", "Appearance")),
                )
                .child(arrow(
                    "appearance-close".into(),
                    "×",
                    palette,
                    cx,
                    |app, cx| app.toggle_appearance_panel(cx),
                )),
        )
        .child(section_title(say("MẪU SÁNG", "LIGHT PRESETS"), palette))
        .child(light)
        .child(section_title(say("MẪU TỐI", "DARK PRESETS"), palette))
        .child(dark)
        .child(section_title(say("CỦA BẠN", "YOUR PROFILES"), palette))
        .child(profiles)
        .child(div().mt_1().text_color(palette.muted).child(if is_profile {
            say(
                "Thay đổi bên dưới được lưu vào profile đang chọn.",
                "Changes below are saved to the selected profile.",
            )
        } else {
            say(
                "Chỉnh bất kỳ mục nào sẽ tạo một profile mới.",
                "Changing anything creates a new profile.",
            )
        }))
        .when(is_profile, |panel| {
            panel.child(
                div()
                    .id("appearance-delete-profile")
                    .mt_1()
                    .cursor_pointer()
                    .text_color(palette.invalid)
                    .child(say("Xóa profile này", "Delete this profile"))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|app, _: &MouseUpEvent, _, cx| app.delete_active_profile(cx)),
                    ),
            )
        })
        .child(section_title(say("PHÔNG CHỮ", "FONTS"), palette))
        .child(fonts)
        .child(section_title(
            say("CỠ VÀ KHOẢNG CÁCH", "SIZE AND SPACING"),
            palette,
        ))
        .child(stepper(
            "sidebar-size",
            say("Chữ mục lục, tệp", "Sidebar text"),
            format!("{sidebar_size:.1}"),
            palette,
            cx,
            set_sidebar(-0.5),
            set_sidebar(0.5),
        ))
        .child(stepper(
            "line-height",
            say("Giãn dòng", "Line height"),
            format!("{line:.2}"),
            palette,
            cx,
            set_line(-0.05),
            set_line(0.05),
        ))
        .child(stepper(
            "heading-size",
            say("Cỡ tiêu đề", "Heading size"),
            format!("{heading:.2}×"),
            palette,
            cx,
            |app, cx| app.set_heading_size(-0.1, cx),
            |app, cx| app.set_heading_size(0.1, cx),
        ))
        .child(stepper(
            "heading-space",
            say("Trên tiêu đề", "Above headings"),
            space.map_or_else(
                || say("Mặc định", "Default").to_string(),
                |ratio| format!("{ratio:.2}×"),
            ),
            palette,
            cx,
            set_space(-0.25),
            set_space(0.25),
        ))
        .child(stepper(
            "code-size",
            say("Cỡ chữ mã", "Code size"),
            format!("{code:.2}×"),
            palette,
            cx,
            set_code(-0.05),
            set_code(0.05),
        ))
        .child(section_title(say("KIỂU", "STYLE"), palette))
        .child(toggle(
            "appearance-heading-rule",
            say("Kẻ dưới tiêu đề", "Rule under headings"),
            theme.typography.heading_rule,
            palette,
            cx,
            |style| style.heading_rule = !style.heading_rule,
        ))
        .child(toggle(
            "appearance-plain-code",
            say("Mã trong dòng cùng màu chữ", "Plain inline code"),
            theme.typography.plain_inline_code,
            palette,
            cx,
            |style| style.plain_inline_code = !style.plain_inline_code,
        ))
        .child(toggle(
            "appearance-roomy-sidebar",
            say("Sidebar thoáng", "Roomy sidebar"),
            theme.typography.roomy_sidebar,
            palette,
            cx,
            |style| style.roomy_sidebar = !style.roomy_sidebar,
        ))
        .child(section_title(
            say("CHUNG CHO MỌI PROFILE", "SHARED BY ALL PROFILES"),
            palette,
        ))
        .child(stepper(
            "text-size",
            say("Cỡ chữ nội dung", "Text size"),
            format!("{rendered_size} px"),
            palette,
            cx,
            move |app, cx| app.set_rendered_font_size(i64::from(rendered_size) - 1, cx),
            move |app, cx| app.set_rendered_font_size(i64::from(rendered_size) + 1, cx),
        ))
}
