use crate::i18n::{Locale, Strings};
use crate::model::MountPoint;
use crate::nfs::sudoers_setup_command;
use crate::storage::AppThemeMode;
use crate::ui::app_view::NfsStationView;
use crate::ui::{IconButtonTone, ghost_icon_button};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogButtonProps, DialogFooter};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::{
    App, ClipboardItem, ParentElement as _, PathPromptOptions, Styled as _, WeakEntity, Window,
    div, px,
};
use std::path::PathBuf;

/// Open the Settings modal dialog (Theme, Language, YAML Export / Import).
///
/// `strings` must be passed by value because callers inside `cx.listener`
/// already hold an exclusive borrow on [`NfsStationView`].
pub fn open_settings_dialog(
    view: WeakEntity<NfsStationView>,
    strings: Strings,
    window: &mut Window,
    cx: &mut App,
) {
    let ok_props = DialogButtonProps::default()
        .ok_text(strings.confirm())
        .show_cancel(false);

    window.open_dialog(cx, move |dialog, _, cx| {
        let Some(view_entity) = view.upgrade() else {
            return dialog;
        };
        let state = view_entity.read(cx);
        let s = state.strings();
        let current_theme = state.theme_mode();
        let current_locale_opt = state.configured_locale();
        let mount_points = state.mount_points().to_vec();

        let theme_index = match current_theme {
            AppThemeMode::System => 0,
            AppThemeMode::Light => 1,
            AppThemeMode::Dark => 2,
        };

        let locale_index = match current_locale_opt {
            None => 0,
            Some(Locale::En) => 1,
            Some(Locale::Ko) => 2,
            Some(Locale::Pl) => 3,
        };

        let view_for_theme = view.clone();
        let view_for_locale = view.clone();
        let view_for_import = view.clone();
        let points_for_export = mount_points.clone();

        let content = v_flex()
            .gap_4()
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(cx.theme().foreground)
                            .child(s.theme()),
                    )
                    .child(
                        RadioGroup::vertical("theme-radio-group")
                            .selected_index(Some(theme_index))
                            .child(Radio::new("theme-system").label(s.system()))
                            .child(Radio::new("theme-light").label(s.light()))
                            .child(Radio::new("theme-dark").label(s.dark()))
                            .on_change(move |idx, window, cx| {
                                let mode = match idx {
                                    1 => AppThemeMode::Light,
                                    2 => AppThemeMode::Dark,
                                    _ => AppThemeMode::System,
                                };
                                let _ = view_for_theme.update(cx, |this, cx| {
                                    this.set_theme_mode(mode, window, cx);
                                });
                                window.refresh();
                            }),
                    ),
            )
            .child(div().h(px(1.)).w_full().bg(cx.theme().border))
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(cx.theme().foreground)
                            .child(s.language()),
                    )
                    .child(
                        RadioGroup::horizontal("locale-radio-group")
                            .selected_index(Some(locale_index))
                            .child(Radio::new("loc-sys").label(s.system()))
                            .child(Radio::new("loc-en").label("EN"))
                            .child(Radio::new("loc-ko").label("한국어"))
                            .child(Radio::new("loc-pl").label("PL"))
                            .on_change(move |idx, window, cx| {
                                let loc = match idx {
                                    1 => Some(Locale::En),
                                    2 => Some(Locale::Ko),
                                    3 => Some(Locale::Pl),
                                    _ => None,
                                };
                                let _ = view_for_locale.update(cx, |this, cx| {
                                    this.set_locale(loc, window, cx);
                                });
                                window.refresh();
                            }),
                    ),
            )
            .child(div().h(px(1.)).w_full().bg(cx.theme().border))
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(cx.theme().foreground)
                            .child(s.config_data()),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("export-yaml-btn")
                                    .flex_1()
                                    .outline()
                                    .icon(IconName::FileOutput)
                                    .label(s.export_config())
                                    .on_click(move |_, window, cx| {
                                        window.close_dialog(cx);
                                        let points = points_for_export.clone();
                                        let default_dir =
                                            dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
                                        let rx = cx.prompt_for_new_path(
                                            &default_dir,
                                            Some("nfs_mount_points.yaml"),
                                        );
                                        window
                                            .spawn(cx, async move |cx| {
                                                if let Ok(Ok(Some(path))) = rx.await {
                                                    let res =
                                                        MountPoint::mount_points_to_yaml(&points)
                                                            .map_err(|e| e.to_string())
                                                            .and_then(|yaml| {
                                                                std::fs::write(&path, yaml)
                                                                    .map_err(|e| e.to_string())
                                                            });
                                                    let _ = cx.update(|window, cx| match res {
                                                        Ok(()) => window.push_notification(
                                                            Notification::success(
                                                                s.export_success(),
                                                            ),
                                                            cx,
                                                        ),
                                                        Err(err) => window.push_notification(
                                                            Notification::error(s.error(&err)),
                                                            cx,
                                                        ),
                                                    });
                                                }
                                            })
                                            .detach();
                                    }),
                            )
                            .child(
                                Button::new("import-yaml-btn")
                                    .flex_1()
                                    .outline()
                                    .icon(IconName::Import)
                                    .label(s.import_config())
                                    .on_click(move |_, window, cx| {
                                        window.close_dialog(cx);
                                        let view_handle = view_for_import.clone();
                                        let rx = cx.prompt_for_paths(PathPromptOptions {
                                            files: true,
                                            directories: false,
                                            multiple: false,
                                            prompt: Some(s.import_config().into()),
                                        });
                                        window
                                            .spawn(cx, async move |cx| {
                                                if let Ok(Ok(Some(paths))) = rx.await
                                                    && let Some(path) = paths.into_iter().next()
                                                {
                                                    let parsed = std::fs::read_to_string(&path)
                                                        .ok()
                                                        .and_then(|yaml| {
                                                            MountPoint::mount_points_from_yaml(
                                                                &yaml,
                                                            )
                                                            .ok()
                                                        });
                                                    let _ = cx.update(|window, cx| {
                                                        if let Some(imported) = parsed {
                                                            let count = imported.len();
                                                            let view_confirm =
                                                                view_handle.clone();
                                                            window.open_alert_dialog(
                                                                cx,
                                                                move |alert, _, _| {
                                                                    let imported_clone =
                                                                        imported.clone();
                                                                    let view_ok =
                                                                        view_confirm.clone();
                                                                    alert
                                                                        .confirm()
                                                                        .title(s.import_config())
                                                                        .description(
                                                                            s.import_confirmation(
                                                                                count,
                                                                            ),
                                                                        )
                                                                        .ok_text(s.confirm())
                                                                        .cancel_text(s.cancel())
                                                                        .on_ok(move |_, window, cx| {
                                                                            let _ = view_ok.update(
                                                                                cx,
                                                                                |this, cx| {
                                                                                    this.import_mount_points(
                                                                                        imported_clone.clone(),
                                                                                        cx,
                                                                                    );
                                                                                },
                                                                            );
                                                                            window.push_notification(
                                                                                Notification::success(
                                                                                    s.import_success(),
                                                                                ),
                                                                                cx,
                                                                            );
                                                                            true
                                                                        })
                                                                },
                                                            );
                                                        } else {
                                                            window.push_notification(
                                                                Notification::error(
                                                                    s.invalid_yaml_error(),
                                                                ),
                                                                cx,
                                                            );
                                                        }
                                                    });
                                                }
                                            })
                                            .detach();
                                    }),
                            ),
                    ),
            )
            .child(div().h(px(1.)).w_full().bg(cx.theme().border))
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(cx.theme().foreground)
                            .child(s.passwordless_mount()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(s.passwordless_mount_hint()),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap_2()
                            .px_2p5()
                            .py_2()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(cx.theme().border)
                            .bg(cx.theme().secondary)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(sudoers_setup_command()),
                            )
                            .child(
                                ghost_icon_button(
                                    "copy-sudoers-btn",
                                    IconName::Copy,
                                    IconButtonTone::Normal,
                                    cx,
                                )
                                .small()
                                .tooltip(s.copy_command())
                                .on_click(move |_, window, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        sudoers_setup_command().to_string(),
                                    ));
                                    window.push_notification(
                                        Notification::success(s.copied_to_clipboard()),
                                        cx,
                                    );
                                }),
                            ),
                    ),
            );

        let footer = DialogFooter::new().child(
            Button::new("settings-dialog-ok")
                .primary()
                .label(s.confirm())
                .cursor_pointer()
                .on_click(|_, window, cx| {
                    window.close_dialog(cx);
                }),
        );

        dialog
            .w(px(420.))
            .title(s.settings())
            .button_props(ok_props.clone())
            .footer(footer)
            .child(content)
    });
}
