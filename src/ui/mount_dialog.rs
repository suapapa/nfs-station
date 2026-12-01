use crate::i18n::Strings;
use crate::model::{
    MountPoint, ValidationError, export_filename_for, generate_id, validate_mount_point,
};
use crate::ui::app_view::NfsStationView;
use crate::ui::{IconButtonTone, ghost_icon_button};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogButtonProps, DialogFooter};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::{
    App, AppContext as _, Entity, Focusable as _, ParentElement as _, PathPromptOptions,
    Styled as _, WeakEntity, Window, div, px,
};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

type SubmitHandler = Rc<dyn Fn(&mut Window, &mut App) -> bool>;

/// Persistent form state for the Add / Edit Mount Point dialog.
struct MountFormState {
    name: Entity<InputState>,
    server_address: Entity<InputState>,
    server_path: Entity<InputState>,
    local_path: Entity<InputState>,
    nfs_version: u8,
    validation_error: Option<String>,
}

/// Open the Add or Edit Mount Point modal dialog.
pub fn open_mount_point_dialog(
    view: WeakEntity<NfsStationView>,
    editing: Option<MountPoint>,
    existing: Vec<MountPoint>,
    s: Strings,
    window: &mut Window,
    cx: &mut App,
) {
    let initial_name = editing.as_ref().map(|m| m.name.clone()).unwrap_or_default();
    let initial_addr = editing
        .as_ref()
        .map(|m| m.server_address.clone())
        .unwrap_or_default();
    let initial_spath = editing
        .as_ref()
        .map(|m| m.server_path.clone())
        .unwrap_or_default();
    let initial_lpath = editing
        .as_ref()
        .map(|m| m.local_path.clone())
        .unwrap_or_default();
    let initial_ver = editing.as_ref().map(|m| m.nfs_version).unwrap_or(4);

    let name_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(s.name())
            .default_value(initial_name)
    });
    let addr_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(s.server_address())
            .default_value(initial_addr)
    });
    let spath_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(s.server_path())
            .default_value(initial_spath)
    });
    let lpath_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(s.local_path())
            .default_value(initial_lpath)
    });

    let form = cx.new(|_| MountFormState {
        name: name_input.clone(),
        server_address: addr_input,
        server_path: spath_input,
        local_path: lpath_input,
        nfs_version: initial_ver,
        validation_error: None,
    });

    let initial_focus = Cell::new(true);
    let is_edit = editing.is_some();
    let editing_for_export = editing.clone();
    let editing_for_submit = editing;
    let existing_rc = Rc::new(existing);
    let form_for_submit = form.clone();

    let submit_form: SubmitHandler = Rc::new(move |window, cx| {
        let (name, server_address, server_path, local_path, nfs_version) = {
            let form_read = form_for_submit.read(cx);
            (
                form_read.name.read(cx).value().to_string(),
                form_read.server_address.read(cx).value().to_string(),
                form_read.server_path.read(cx).value().to_string(),
                form_read.local_path.read(cx).value().to_string(),
                form_read.nfs_version,
            )
        };

        let candidate = MountPoint {
            id: editing_for_submit
                .as_ref()
                .map(|m| m.id.clone())
                .unwrap_or_else(|| generate_id(0)),
            name,
            server_address,
            server_path,
            local_path,
            is_mounted: editing_for_submit.as_ref().is_some_and(|m| m.is_mounted),
            nfs_version,
        };

        let editing_id = editing_for_submit.as_ref().map(|m| m.id.as_str());
        match validate_mount_point(&candidate, &existing_rc, editing_id) {
            Ok(()) => {
                let _ = view.update(cx, |this, cx| {
                    if let Some(ref orig) = editing_for_submit {
                        this.update_mount_point(&orig.id, candidate, cx);
                    } else {
                        this.add_mount_point(candidate, cx);
                    }
                });
                true
            }
            Err(err) => {
                let msg = match err {
                    ValidationError::EmptyField => s.validation_error().to_string(),
                    ValidationError::DuplicateName => s.duplicate_name_error().to_string(),
                    ValidationError::DuplicateLocalPath => s.duplicate_path_error().to_string(),
                    ValidationError::InvalidNfsVersion(v) => {
                        s.error(&format!("NFSv{v}")).to_string()
                    }
                };
                form_for_submit.update(cx, |state, cx| {
                    state.validation_error = Some(msg);
                    cx.notify();
                });
                window.refresh();
                false
            }
        }
    });

    let submit_for_action = submit_form.clone();
    let ok_props = DialogButtonProps::default()
        .ok_text(s.confirm())
        .cancel_text(s.cancel())
        .show_cancel(true)
        .on_ok(move |_, window, cx| submit_for_action(window, cx));

    window.open_dialog(cx, move |dialog, window, cx| {
        if initial_focus.replace(false) {
            name_input.focus_handle(cx).focus(window, cx);
        }

        let form_state = form.read(cx);
        let current_ver = form_state.nfs_version;
        let validation_err = form_state.validation_error.clone();
        let form_for_import = form.clone();
        let form_for_v3 = form.clone();
        let form_for_v4 = form.clone();
        let editing_export = editing_for_export.clone();
        let submit_for_btn = submit_form.clone();

        let title_row = h_flex()
            .w_full()
            .pr_9()
            .items_center()
            .gap_2()
            .child(div().truncate().child(if is_edit {
                s.edit_mount_point()
            } else {
                s.add_mount_point()
            }))
            .child(if let Some(mp) = editing_export {
                ghost_icon_button(
                    "export-single-json",
                    IconName::FileOutput,
                    IconButtonTone::Normal,
                    cx,
                )
                .small()
                .tooltip(s.export_config())
                .on_click(move |_, window, cx| {
                    let mp_clone = mp.clone();
                    let default_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
                    let suggested = export_filename_for(&mp_clone.name);
                    let rx = cx.prompt_for_new_path(&default_dir, Some(&suggested));
                    window
                        .spawn(cx, async move |cx| {
                            if let Ok(Ok(Some(path))) = rx.await {
                                let res = mp_clone
                                    .to_json_string()
                                    .map_err(|e| e.to_string())
                                    .and_then(|json| {
                                        std::fs::write(&path, json).map_err(|e| e.to_string())
                                    });
                                let _ = cx.update(|window, cx| match res {
                                    Ok(()) => window.push_notification(
                                        Notification::success(s.export_success()),
                                        cx,
                                    ),
                                    Err(err) => window
                                        .push_notification(Notification::error(s.error(&err)), cx),
                                });
                            }
                        })
                        .detach();
                })
            } else {
                ghost_icon_button(
                    "import-single-json",
                    IconName::Import,
                    IconButtonTone::Normal,
                    cx,
                )
                .small()
                .tooltip(s.import_config())
                .on_click(move |_, window, cx| {
                    let form_handle = form_for_import.clone();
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
                                    .and_then(|raw| MountPoint::from_json_str(&raw).ok());
                                let _ = cx.update(|window, cx| {
                                    if let Some(mp) = parsed {
                                        form_handle.update(cx, |state, cx| {
                                            state.name.update(cx, |i, cx| {
                                                i.set_value(mp.name, window, cx);
                                            });
                                            state.server_address.update(cx, |i, cx| {
                                                i.set_value(mp.server_address, window, cx);
                                            });
                                            state.server_path.update(cx, |i, cx| {
                                                i.set_value(mp.server_path, window, cx);
                                            });
                                            state.local_path.update(cx, |i, cx| {
                                                i.set_value(mp.local_path, window, cx);
                                            });
                                            state.nfs_version = mp.nfs_version;
                                            state.validation_error = None;
                                            cx.notify();
                                        });
                                        window.refresh();
                                    } else {
                                        window.push_notification(
                                            Notification::error(s.invalid_json_error()),
                                            cx,
                                        );
                                    }
                                });
                            }
                        })
                        .detach();
                })
            });

        let version_selector = v_flex()
            .gap_1p5()
            .child(
                div()
                    .text_sm()
                    .font_medium()
                    .text_color(cx.theme().foreground)
                    .child(s.nfs_version()),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("nfs-v3")
                            .label("NFSv3")
                            .with_variant(if current_ver == 3 {
                                gpui_kit::component::button::ButtonVariant::Primary
                            } else {
                                gpui_kit::component::button::ButtonVariant::Secondary
                            })
                            .on_click(move |_, window, cx| {
                                form_for_v3.update(cx, |state, cx| {
                                    state.nfs_version = 3;
                                    cx.notify();
                                });
                                window.refresh();
                            }),
                    )
                    .child(
                        Button::new("nfs-v4")
                            .label("NFSv4")
                            .with_variant(if current_ver == 4 {
                                gpui_kit::component::button::ButtonVariant::Primary
                            } else {
                                gpui_kit::component::button::ButtonVariant::Secondary
                            })
                            .on_click(move |_, window, cx| {
                                form_for_v4.update(cx, |state, cx| {
                                    state.nfs_version = 4;
                                    cx.notify();
                                });
                                window.refresh();
                            }),
                    ),
            );

        let body = v_flex()
            .gap_3()
            .child(field_group(s.name(), &form_state.name, cx))
            .child(field_group(
                s.server_address(),
                &form_state.server_address,
                cx,
            ))
            .child(field_group(s.server_path(), &form_state.server_path, cx))
            .child(field_group(s.local_path(), &form_state.local_path, cx))
            .child(version_selector)
            .when_some(validation_err, |this, err| {
                this.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded(px(6.))
                        .bg(cx.theme().danger.opacity(0.15))
                        .border_1()
                        .border_color(cx.theme().danger)
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(err),
                )
            });

        let footer = DialogFooter::new()
            .child(
                Button::new("mount-dialog-cancel")
                    .label(s.cancel())
                    .cursor_pointer()
                    .on_click(|_, window, cx| {
                        window.close_dialog(cx);
                    }),
            )
            .child(
                Button::new("mount-dialog-ok")
                    .primary()
                    .label(s.confirm())
                    .cursor_pointer()
                    .on_click(move |_, window, cx| {
                        if submit_for_btn(window, cx) {
                            window.close_dialog(cx);
                        }
                    }),
            );

        dialog
            .w(px(460.))
            .title(title_row)
            .button_props(ok_props.clone())
            .footer(footer)
            .child(body)
    });
}

fn field_group(label: &str, state: &Entity<InputState>, cx: &App) -> impl gpui_kit::IntoElement {
    v_flex()
        .gap_1()
        .child(
            div()
                .text_sm()
                .font_medium()
                .text_color(cx.theme().foreground)
                .child(label.to_string()),
        )
        .child(Input::new(state))
}

trait WhenSomeExt: Sized {
    fn when_some<T>(self, option: Option<T>, f: impl FnOnce(Self, T) -> Self) -> Self;
}

impl<E: gpui_kit::ParentElement> WhenSomeExt for E {
    fn when_some<T>(self, option: Option<T>, f: impl FnOnce(Self, T) -> Self) -> Self {
        if let Some(val) = option {
            f(self, val)
        } else {
            self
        }
    }
}
