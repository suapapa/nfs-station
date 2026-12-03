pub mod app_view;
pub mod mount_dialog;
pub mod settings_dialog;

use crate::storage::AppThemeMode;
use app_view::NfsStationView;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Theme, ThemeConfig, ThemeMode, ThemeSet, TitleBar};
use gpui_kit::{
    App, AppContext as _, Bounds, ElementId, KeyBinding, Menu, MenuItem, Styled as _, Window,
    WindowBounds, WindowOptions, actions, px, size,
};
use std::rc::Rc;

const BRICK_CLOUD_THEME_JSON: &str = include_str!("brick_cloud_theme.json");

actions!(
    nfs_station,
    [
        Quit,
        NewMount,
        RefreshAll,
        FocusSearch,
        OpenSettings,
        SelectPrev,
        SelectNext,
        ToggleSelectedMount,
        OpenSelectedFinder,
        EditSelected,
    ]
);

#[derive(Clone, Copy)]
pub(crate) enum IconButtonTone {
    Normal,
    Danger,
}

/// Build an icon-only ghost button with clear hover color and pointer cursor in Light & Dark themes.
pub(crate) fn ghost_icon_button(
    id: impl Into<ElementId>,
    icon: IconName,
    tone: IconButtonTone,
    cx: &App,
) -> Button {
    let hover_accent = match tone {
        IconButtonTone::Normal => cx.theme().blue,
        IconButtonTone::Danger => cx.theme().red,
    };
    let custom = ButtonCustomVariant::new(cx)
        .color(cx.theme().transparent)
        .foreground(cx.theme().muted_foreground)
        .hover(hover_accent.opacity(0.14))
        .hover_foreground(hover_accent)
        .active(hover_accent.opacity(0.22));

    Button::new(id).custom(custom).icon(icon).cursor_pointer()
}

fn parse_brick_cloud_themes() -> Option<(ThemeConfig, ThemeConfig)> {
    let set: ThemeSet = serde_json::from_str(BRICK_CLOUD_THEME_JSON).ok()?;
    let light = set
        .themes
        .iter()
        .find(|t| t.mode == ThemeMode::Light)
        .cloned()?;
    let dark = set
        .themes
        .iter()
        .find(|t| t.mode == ThemeMode::Dark)
        .cloned()?;
    Some((light, dark))
}

/// Install the icon-inspired Brick & Cloud light and dark themes into `gpui-component`.
pub fn install_app_theme(cx: &mut App) {
    if let Some((light, dark)) = parse_brick_cloud_themes() {
        let mode = Theme::global(cx).mode;
        {
            let theme = Theme::global_mut(cx);
            theme.light_theme = Rc::new(light);
            theme.dark_theme = Rc::new(dark);
        }
        Theme::change(mode, None, cx);
    }
}

/// Apply the persisted [`AppThemeMode`] to the active `gpui-component` [`Theme`].
pub fn apply_theme_mode(mode: AppThemeMode, window: Option<&mut Window>, cx: &mut App) {
    match mode {
        AppThemeMode::System => {
            Theme::sync_system_appearance(window, cx);
        }
        AppThemeMode::Light => {
            Theme::change(ThemeMode::Light, window, cx);
        }
        AppThemeMode::Dark => {
            Theme::change(ThemeMode::Dark, window, cx);
        }
    }
}

/// Register application key bindings (used by both the live app and headless UI tests).
pub fn bind_app_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-n", NewMount, None),
        KeyBinding::new("cmd-r", RefreshAll, None),
        KeyBinding::new("cmd-f", FocusSearch, None),
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("up", SelectPrev, Some("NfsWorkspace")),
        KeyBinding::new("down", SelectNext, Some("NfsWorkspace")),
        KeyBinding::new("cmd-m", ToggleSelectedMount, None),
        KeyBinding::new("cmd-o", OpenSelectedFinder, None),
        KeyBinding::new("cmd-e", EditSelected, None),
    ]);
}

/// Open a fresh main application window.
fn open_main_window(cx: &mut App) {
    let window_bounds = Bounds::centered(None, size(px(920.), px(600.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(window_bounds)),
        window_min_size: Some(size(px(700.), px(460.))),
        ..TitleBar::window_options()
    };

    if let Err(err) = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| NfsStationView::new(window, cx))
    }) {
        eprintln!("failed to open window: {err}");
    }
}

/// Activate an existing window, or recreate the main window after the title-bar close button.
///
/// On macOS, closing the last window does not quit the process. Clicking the Dock icon
/// (or reopening via Finder) triggers GPUI's application reopen callback.
fn ensure_main_window(cx: &mut App) {
    if let Some(handle) = cx.windows().first().copied() {
        let _ = handle.update(cx, |_, window, _| {
            window.activate_window();
        });
        cx.activate(true);
        return;
    }

    open_main_window(cx);
    cx.activate(true);
}

/// Launch the GPUI desktop application.
pub fn run() {
    let app = gpui_kit::application().with_assets(gpui_kit::assets::AllAssets);

    // Restore the UI when the user clicks the Dock icon after closing the window with ✕.
    app.on_reopen(ensure_main_window);

    app.run(|cx: &mut App| {
        gpui_kit::init(cx);
        install_app_theme(cx);
        bind_app_keys(cx);

        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.set_menus(vec![Menu {
            name: "NFS Station".into(),
            items: vec![
                MenuItem::action("Settings...", OpenSettings),
                MenuItem::separator(),
                MenuItem::action("Quit NFS Station", Quit),
            ],
            disabled: false,
        }]);
        cx.activate(true);
        open_main_window(cx);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brick_cloud_theme_parses_light_and_dark() {
        let (light, dark) = parse_brick_cloud_themes().expect("valid brick & cloud theme json");
        assert_eq!(light.mode, ThemeMode::Light);
        assert_eq!(dark.mode, ThemeMode::Dark);
    }
}
