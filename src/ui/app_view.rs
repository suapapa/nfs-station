use crate::i18n::{Locale, Strings, tr};
use crate::model::{MountPoint, export_filename_for, insert_mount_point_at_slot};
use crate::nfs::{MountRuntimeStatus, NfsService, build_mount_command, format_bytes, resolve_path};
use crate::storage::{AppConfig, AppThemeMode, ConfigStore};
use crate::ui::mount_dialog::open_mount_point_dialog;
use crate::ui::settings_dialog::open_settings_dialog;
use crate::ui::{
    EditSelected, FocusSearch, IconButtonTone, NewMount, OpenSelectedFinder, OpenSettings,
    RefreshAll, SelectNext, SelectPrev, ToggleSelectedMount, apply_theme_mode, ghost_icon_button,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, TitleBar,
    WindowExt as _, h_flex, h_resizable, resizable_panel, v_flex,
};
use gpui_kit::{
    App, AppContext as _, ClipboardItem, Context, DragMoveEvent, Entity, FocusHandle,
    Focusable as _, InteractiveElement as _, IntoElement, ParentElement as _, PathPromptOptions,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _,
    Window, div, px,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Clone)]
struct DragMountItem {
    index: usize,
    name: SharedString,
}

struct DragGhost {
    label: SharedString,
}

impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .px_3()
            .py_1p5()
            .rounded(px(6.))
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .shadow_md()
            .text_sm()
            .text_color(cx.theme().foreground)
            .child(self.label.clone())
    }
}

/// Main GPUI master-detail workspace view for NFS Station.
pub struct NfsStationView {
    store: ConfigStore,
    config: AppConfig,
    focus_handle: FocusHandle,
    search_input: Entity<InputState>,
    search_query: String,
    selected_id: Option<String>,
    runtime_stats: HashMap<String, MountRuntimeStatus>,
    busy_ids: HashSet<String>,
    is_refreshing: bool,
    dragging_index: Option<usize>,
    drop_insertion_slot: Option<usize>,
}

impl NfsStationView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new_with_store(ConfigStore::default_store(), window, cx)
    }

    pub fn new_with_store(store: ConfigStore, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let config = store.load_or_migrate();
        apply_theme_mode(config.theme_mode, Some(window), cx);

        let weak_self = cx.entity().downgrade();
        window
            .observe_window_appearance(move |window, cx| {
                let is_system = weak_self
                    .upgrade()
                    .is_some_and(|v| v.read(cx).config.theme_mode == AppThemeMode::System);
                if is_system {
                    apply_theme_mode(AppThemeMode::System, Some(window), cx);
                }
            })
            .detach();

        let loc = config.locale.unwrap_or_else(Locale::detect_system);
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr(loc).search_placeholder()));

        cx.subscribe(&search_input, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.search_query = input.read(cx).value().to_string();
                this.ensure_valid_selection();
                cx.notify();
            }
        })
        .detach();

        let selected_id = config.mount_points.first().map(|m| m.id.clone());

        let mut view = Self {
            store,
            config,
            focus_handle: cx.focus_handle(),
            search_input,
            search_query: String::new(),
            selected_id,
            runtime_stats: HashMap::new(),
            busy_ids: HashSet::new(),
            is_refreshing: false,
            dragging_index: None,
            drop_insertion_slot: None,
        };
        view.refresh_all_mount_statuses(cx);
        view
    }

    pub fn strings(&self) -> Strings {
        let loc = self.config.locale.unwrap_or_else(Locale::detect_system);
        tr(loc)
    }

    pub fn theme_mode(&self) -> AppThemeMode {
        self.config.theme_mode
    }

    pub fn configured_locale(&self) -> Option<Locale> {
        self.config.locale
    }

    pub fn mount_points(&self) -> &[MountPoint] {
        &self.config.mount_points
    }

    pub fn selected_id(&self) -> Option<&str> {
        self.selected_id.as_deref()
    }

    pub fn select_id(&mut self, id: String, cx: &mut Context<Self>) {
        if self.selected_id.as_deref() != Some(id.as_str()) {
            self.selected_id = Some(id);
            cx.notify();
        }
    }

    fn ensure_valid_selection(&mut self) {
        let filtered = self.filtered_indices();
        if let Some(ref sel) = self.selected_id
            && filtered
                .iter()
                .any(|&idx| self.config.mount_points[idx].id == *sel)
        {
            return;
        }
        self.selected_id = filtered
            .first()
            .map(|&idx| self.config.mount_points[idx].id.clone());
    }

    fn filtered_indices(&self) -> Vec<usize> {
        let query = self.search_query.trim().to_ascii_lowercase();
        self.config
            .mount_points
            .iter()
            .enumerate()
            .filter(|(_, mp)| {
                if query.is_empty() {
                    return true;
                }
                mp.name.to_ascii_lowercase().contains(&query)
                    || mp.server_address.to_ascii_lowercase().contains(&query)
                    || mp.server_path.to_ascii_lowercase().contains(&query)
                    || mp.local_path.to_ascii_lowercase().contains(&query)
            })
            .map(|(idx, _)| idx)
            .collect()
    }

    fn selected_entry(&self) -> Option<(usize, &MountPoint)> {
        let sel = self.selected_id.as_deref()?;
        self.config
            .mount_points
            .iter()
            .enumerate()
            .find(|(_, mp)| mp.id == sel)
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let filtered = self.filtered_indices();
        if filtered.is_empty() {
            return;
        }
        let current_pos = self
            .selected_id
            .as_deref()
            .and_then(|sel| {
                filtered
                    .iter()
                    .position(|&idx| self.config.mount_points[idx].id == sel)
            })
            .unwrap_or(0);
        let next_pos = if delta < 0 {
            current_pos.saturating_sub(delta.unsigned_abs())
        } else {
            (current_pos + delta as usize).min(filtered.len() - 1)
        };
        self.selected_id = Some(self.config.mount_points[filtered[next_pos]].id.clone());
        cx.notify();
    }

    fn save_config(&self) {
        if let Err(err) = self.store.save(&self.config) {
            eprintln!("failed to save config: {err}");
        }
    }

    pub fn set_theme_mode(
        &mut self,
        mode: AppThemeMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.config.theme_mode == mode {
            return;
        }
        self.config.theme_mode = mode;
        apply_theme_mode(mode, Some(window), cx);
        self.save_config();
        cx.notify();
    }

    pub fn set_locale(&mut self, locale: Option<Locale>, cx: &mut Context<Self>) {
        if self.config.locale == locale {
            return;
        }
        self.config.locale = locale;
        self.save_config();
        cx.notify();
    }

    pub fn add_mount_point(&mut self, mp: MountPoint, cx: &mut Context<Self>) {
        let new_id = mp.id.clone();
        self.config.mount_points.push(mp);
        self.selected_id = Some(new_id);
        self.save_config();
        self.refresh_all_mount_statuses(cx);
        cx.notify();
    }

    pub fn update_mount_point(&mut self, id: &str, updated: MountPoint, cx: &mut Context<Self>) {
        if let Some(slot) = self.config.mount_points.iter_mut().find(|m| m.id == id) {
            *slot = updated;
            self.save_config();
            self.refresh_all_mount_statuses(cx);
            cx.notify();
        }
    }

    pub fn delete_mount_point(&mut self, id: &str, cx: &mut Context<Self>) {
        self.config.mount_points.retain(|m| m.id != id);
        self.runtime_stats.remove(id);
        self.ensure_valid_selection();
        self.save_config();
        cx.notify();
    }

    pub fn import_mount_points(&mut self, imported: Vec<MountPoint>, cx: &mut Context<Self>) {
        self.config.mount_points = imported;
        self.runtime_stats.clear();
        self.selected_id = self.config.mount_points.first().map(|m| m.id.clone());
        self.save_config();
        self.refresh_all_mount_statuses(cx);
        cx.notify();
    }

    pub fn insert_at_slot(
        &mut self,
        from_index: usize,
        insert_slot: usize,
        cx: &mut Context<Self>,
    ) {
        self.dragging_index = None;
        self.drop_insertion_slot = None;
        if insert_mount_point_at_slot(&mut self.config.mount_points, from_index, insert_slot) {
            self.save_config();
        }
        cx.notify();
    }

    fn clear_drag_state(&mut self, cx: &mut Context<Self>) {
        if self.dragging_index.is_some() || self.drop_insertion_slot.is_some() {
            self.dragging_index = None;
            self.drop_insertion_slot = None;
            cx.notify();
        }
    }

    pub fn refresh_all_mount_statuses(&mut self, cx: &mut Context<Self>) {
        if self.config.mount_points.is_empty() {
            self.runtime_stats.clear();
            return;
        }
        self.is_refreshing = true;
        let paths: Vec<(String, String)> = self
            .config
            .mount_points
            .iter()
            .map(|m| (m.id.clone(), m.local_path.clone()))
            .collect();

        cx.spawn(async move |this, cx| {
            let results = cx
                .background_executor()
                .spawn(async move { NfsService::inspect_all(paths) })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.is_refreshing = false;
                for status in results {
                    if let Some(mp) = this
                        .config
                        .mount_points
                        .iter_mut()
                        .find(|m| m.id == status.id)
                    {
                        mp.is_mounted = status.is_mounted;
                    }
                    this.runtime_stats.insert(status.id.clone(), status);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle_mount(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mp) = self
            .config
            .mount_points
            .iter()
            .find(|m| m.id == id)
            .cloned()
        else {
            return;
        };
        if self.busy_ids.contains(&id) {
            return;
        }
        let s = self.strings();
        self.busy_ids.insert(id.clone());
        cx.notify();

        window.push_notification(
            Notification::info(if mp.is_mounted {
                s.unmounting()
            } else {
                s.mounting()
            }),
            cx,
        );

        let weak_window = window.window_handle();
        cx.spawn(async move |this, cx| {
            let was_mounted = mp.is_mounted;
            let local_path = mp.local_path.clone();
            let id_for_inspect = id.clone();
            let (result, refreshed) = cx
                .background_executor()
                .spawn(async move {
                    let res = if was_mounted {
                        NfsService::unmount(&mp)
                    } else {
                        NfsService::mount(&mp)
                    };
                    let stats = if res.is_ok() {
                        NfsService::inspect_all(vec![(id_for_inspect, local_path)])
                            .into_iter()
                            .next()
                    } else {
                        None
                    };
                    (res, stats)
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.busy_ids.remove(&id);
                if result.is_ok()
                    && let Some(slot) = this.config.mount_points.iter_mut().find(|m| m.id == id)
                {
                    slot.is_mounted = !was_mounted;
                }
                if let Some(stat) = refreshed {
                    this.runtime_stats.insert(id.clone(), stat);
                }
                cx.notify();
            });

            let _ = weak_window.update(cx, |_, window, cx| match result {
                Ok(()) => window.push_notification(
                    Notification::success(if was_mounted {
                        s.unmount_success()
                    } else {
                        s.mount_success()
                    }),
                    cx,
                ),
                Err(err) => {
                    window.push_notification(Notification::error(s.error(&err.to_string())), cx)
                }
            });
        })
        .detach();
    }

    fn confirm_delete(
        &self,
        id: String,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let s = self.strings();
        let weak_self = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let view = weak_self.clone();
            let id_clone = id.clone();
            alert
                .confirm()
                .title(s.delete_mount_point())
                .description(s.delete_confirmation(&name))
                .ok_text(s.delete())
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(s.cancel())
                .on_ok(move |_, _, cx| {
                    let _ = view.update(cx, |this, cx| {
                        this.delete_mount_point(&id_clone, cx);
                    });
                    true
                })
        });
    }

    fn open_add_dialog(&self, window: &mut Window, cx: &mut Context<Self>) {
        let existing = self.config.mount_points.clone();
        let s = self.strings();
        let weak = cx.entity().downgrade();
        open_mount_point_dialog(weak, None, existing, s, window, cx);
    }

    fn open_edit_dialog(&self, mp: MountPoint, window: &mut Window, cx: &mut Context<Self>) {
        let existing = self.config.mount_points.clone();
        let s = self.strings();
        let weak = cx.entity().downgrade();
        open_mount_point_dialog(weak, Some(mp), existing, s, window, cx);
    }

    fn import_yaml_via_picker(&self, window: &mut Window, cx: &mut Context<Self>) {
        let s = self.strings();
        let weak = cx.entity().downgrade();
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
                        .and_then(|yaml| MountPoint::mount_points_from_yaml(&yaml).ok());
                    let _ = cx.update(|window, cx| {
                        if let Some(imported) = parsed {
                            let count = imported.len();
                            let view_confirm = weak.clone();
                            window.open_alert_dialog(cx, move |alert, _, _| {
                                let imported_clone = imported.clone();
                                let view_ok = view_confirm.clone();
                                alert
                                    .confirm()
                                    .title(s.import_config())
                                    .description(s.import_confirmation(count))
                                    .ok_text(s.confirm())
                                    .cancel_text(s.cancel())
                                    .on_ok(move |_, window, cx| {
                                        let _ = view_ok.update(cx, |this, cx| {
                                            this.import_mount_points(imported_clone.clone(), cx);
                                        });
                                        window.push_notification(
                                            Notification::success(s.import_success()),
                                            cx,
                                        );
                                        true
                                    })
                            });
                        } else {
                            window
                                .push_notification(Notification::error(s.invalid_yaml_error()), cx);
                        }
                    });
                }
            })
            .detach();
    }

    fn export_single_json(&self, mp: MountPoint, window: &mut Window, cx: &mut App) {
        let s = self.strings();
        let default_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let suggested = export_filename_for(&mp.name);
        let rx = cx.prompt_for_new_path(&default_dir, Some(&suggested));
        window
            .spawn(cx, async move |cx| {
                if let Ok(Ok(Some(path))) = rx.await {
                    let res = mp
                        .to_json_string()
                        .map_err(|e| e.to_string())
                        .and_then(|json| std::fs::write(&path, json).map_err(|e| e.to_string()));
                    let _ = cx.update(|window, cx| match res {
                        Ok(()) => {
                            window.push_notification(Notification::success(s.export_success()), cx)
                        }
                        Err(err) => {
                            window.push_notification(Notification::error(s.error(&err)), cx)
                        }
                    });
                }
            })
            .detach();
    }

    fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.strings();
        let total = self.config.mount_points.len();
        let active = self
            .config
            .mount_points
            .iter()
            .filter(|m| m.is_mounted)
            .count();

        TitleBar::new().child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .pr_3()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .p_1()
                                .rounded(px(6.))
                                .bg(cx.theme().primary.opacity(0.14))
                                .text_color(cx.theme().primary)
                                .child(Icon::new(IconName::Server).small()),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child(s.app_title()),
                        )
                        .when(total > 0, |this| {
                            this.child(
                                h_flex()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_full()
                                    .bg(if active > 0 {
                                        cx.theme().green.opacity(0.14)
                                    } else {
                                        cx.theme().secondary
                                    })
                                    .items_center()
                                    .gap_1p5()
                                    .child(div().size(px(6.)).rounded_full().bg(if active > 0 {
                                        cx.theme().green
                                    } else {
                                        cx.theme().muted_foreground.opacity(0.5)
                                    }))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(if active > 0 {
                                                cx.theme().green
                                            } else {
                                                cx.theme().muted_foreground
                                            })
                                            .child(s.active_summary(active, total)),
                                    ),
                            )
                        }),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            ghost_icon_button(
                                "refresh-btn",
                                IconName::RefreshCw,
                                IconButtonTone::Normal,
                                cx,
                            )
                            .small()
                            .loading(self.is_refreshing)
                            .tooltip(format!("{} (⌘R)", s.refresh_status()))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_all_mount_statuses(cx);
                            })),
                        )
                        .child(
                            ghost_icon_button(
                                "settings-btn",
                                IconName::Settings,
                                IconButtonTone::Normal,
                                cx,
                            )
                            .small()
                            .tooltip(format!("{} (⌘,)", s.settings()))
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    let s = this.strings();
                                    let weak = cx.entity().downgrade();
                                    open_settings_dialog(weak, s, window, cx);
                                },
                            )),
                        )
                        .child(
                            Button::new("add-mount-btn")
                                .primary()
                                .small()
                                .icon(IconName::Plus)
                                .label(s.add_mount_point())
                                .cursor_pointer()
                                .tooltip("⌘N")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_add_dialog(window, cx);
                                })),
                        ),
                ),
        )
    }

    fn render_sidebar_row(
        &self,
        idx: usize,
        mp: &MountPoint,
        is_filtered: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_selected = self.selected_id.as_deref() == Some(mp.id.as_str());
        let is_busy = self.busy_ids.contains(&mp.id);
        let id_for_select = mp.id.clone();
        let id_for_switch = mp.id.clone();
        let can_drag = !is_filtered;

        let status_dot = div()
            .size(px(8.))
            .rounded_full()
            .flex_shrink_0()
            .bg(if is_busy {
                cx.theme().warning
            } else if mp.is_mounted {
                cx.theme().green
            } else {
                cx.theme().muted_foreground.opacity(0.35)
            });

        let is_being_dragged = self.dragging_index == Some(idx);

        let mut row = h_flex()
            .id(("mount-row", idx))
            .test_support()
            .w_full()
            .px_2p5()
            .py_2()
            .rounded(px(8.))
            .border_1()
            .cursor_pointer()
            .items_center()
            .justify_between()
            .gap_2()
            .when(is_being_dragged, |this| this.opacity(0.45))
            .bg(if is_selected {
                cx.theme().list_active
            } else {
                cx.theme().transparent
            })
            .border_color(if is_selected {
                cx.theme().list_active_border
            } else {
                cx.theme().transparent
            })
            .hover(|style| {
                if is_selected {
                    style
                } else {
                    style.bg(cx.theme().list_hover)
                }
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_id(id_for_select.clone(), cx);
            }));

        if can_drag {
            row = row
                .on_drag_move::<DragMountItem>(cx.listener(
                    move |this, event: &DragMoveEvent<DragMountItem>, _, cx| {
                        if !event.bounds.contains(&event.event.position) {
                            return;
                        }
                        let mid_y = event.bounds.origin.y + event.bounds.size.height * 0.5;
                        let raw_slot = if event.event.position.y < mid_y {
                            idx
                        } else {
                            idx + 1
                        };
                        let from = event.drag(cx).index;
                        let next_slot = if raw_slot == from || raw_slot == from + 1 {
                            None
                        } else {
                            Some(raw_slot)
                        };
                        if this.drop_insertion_slot != next_slot
                            || this.dragging_index != Some(from)
                        {
                            this.drop_insertion_slot = next_slot;
                            this.dragging_index = Some(from);
                            cx.notify();
                        }
                    },
                ))
                .on_drop(cx.listener(move |this, drag: &DragMountItem, _, cx| {
                    let slot = this.drop_insertion_slot.unwrap_or(idx);
                    this.insert_at_slot(drag.index, slot, cx);
                }));
        }

        let left = h_flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_2()
            .when(can_drag, |this| {
                this.child(
                    div()
                        .id(("drag-handle", idx))
                        .test_support()
                        .p_0p5()
                        .rounded(px(4.))
                        .cursor_grab()
                        .text_color(cx.theme().muted_foreground.opacity(0.65))
                        .hover(|style| {
                            style
                                .bg(cx.theme().blue.opacity(0.14))
                                .text_color(cx.theme().blue)
                        })
                        .child(Icon::new(IconName::GripVertical).xsmall())
                        .on_drag(
                            DragMountItem {
                                index: idx,
                                name: mp.name.clone().into(),
                            },
                            |drag, _, _, cx| {
                                cx.new(|_| DragGhost {
                                    label: drag.name.clone(),
                                })
                            },
                        ),
                )
            })
            .child(status_dot)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .font_medium()
                            .text_color(cx.theme().foreground)
                            .child(mp.name.clone()),
                    )
                    .child(
                        h_flex()
                            .min_w_0()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(mp.server_address.clone()),
                            )
                            .child(
                                div()
                                    .px_1()
                                    .rounded(px(4.))
                                    .bg(cx.theme().secondary)
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("v{}", mp.nfs_version)),
                            ),
                    ),
            );

        let right = Switch::new(("switch-mount", idx))
            .small()
            .checked(mp.is_mounted)
            .disabled(is_busy)
            .color(cx.theme().green)
            .on_change(cx.listener(move |this, _, window, cx| {
                this.toggle_mount(id_for_switch.clone(), window, cx);
            }));

        row.child(left).child(right)
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.strings();
        let filtered = self.filtered_indices();
        let is_filtered = !self.search_query.trim().is_empty();
        let total = self.config.mount_points.len();
        let active = self
            .config
            .mount_points
            .iter()
            .filter(|m| m.is_mounted)
            .count();

        let mut list_items: Vec<gpui_kit::AnyElement> = Vec::with_capacity(filtered.len() * 2 + 1);
        for (pos, idx) in filtered.iter().copied().enumerate() {
            let show_gap = !is_filtered && self.drop_insertion_slot == Some(pos);
            list_items.push(render_insertion_gap(show_gap, cx).into_any_element());
            let mp = &self.config.mount_points[idx];
            list_items.push(
                self.render_sidebar_row(idx, mp, is_filtered, cx)
                    .into_any_element(),
            );
        }
        if !filtered.is_empty() {
            let end_slot = filtered.len();
            let show_end_gap = !is_filtered && self.drop_insertion_slot == Some(end_slot);
            list_items.push(render_insertion_gap(show_end_gap, cx).into_any_element());
        }

        v_flex()
            .size_full()
            .bg(cx.theme().sidebar)
            .child(
                div().p_3().pb_2().child(
                    Input::new(&self.search_input)
                        .small()
                        .cleanable(true)
                        .prefix(Icon::new(IconName::Search).small())
                        .suffix(Kbd::label("⌘F")),
                ),
            )
            .child(if list_items.is_empty() {
                v_flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .px_4()
                    .text_center()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(if total == 0 {
                        s.no_mount_points()
                    } else {
                        s.no_search_results()
                    })
                    .into_any_element()
            } else {
                v_flex()
                    .id("sidebar-mount-list")
                    .flex_1()
                    .w_full()
                    .overflow_y_scrollbar()
                    .px_2()
                    .py_1()
                    .on_drop(cx.listener(|this, drag: &DragMountItem, _, cx| {
                        if let Some(slot) = this.drop_insertion_slot {
                            this.insert_at_slot(drag.index, slot, cx);
                        } else {
                            this.clear_drag_state(cx);
                        }
                    }))
                    .children(list_items)
                    .into_any_element()
            })
            .child(
                h_flex()
                    .w_full()
                    .px_3()
                    .py_2()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .items_center()
                    .justify_between()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(s.sidebar_footer_summary(total, active))
                    .child(Kbd::label("↑↓")),
            )
    }

    fn render_inspector(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.strings();

        let Some((idx, mp)) = self.selected_entry() else {
            return v_flex()
                .size_full()
                .bg(cx.theme().secondary.opacity(0.28))
                .items_center()
                .justify_center()
                .p_8()
                .gap_4()
                .child(
                    div()
                        .p_4()
                        .rounded_full()
                        .bg(cx.theme().primary.opacity(0.12))
                        .text_color(cx.theme().primary)
                        .child(Icon::new(IconName::Server).size_10()),
                )
                .child(
                    v_flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_base()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child(if self.config.mount_points.is_empty() {
                                    s.no_mount_points()
                                } else {
                                    s.select_mount_point()
                                }),
                        )
                        .when(self.config.mount_points.is_empty(), |this| {
                            this.child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(s.empty_hint()),
                            )
                        }),
                )
                .when(self.config.mount_points.is_empty(), |this| {
                    this.child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("empty-add-btn")
                                    .primary()
                                    .icon(IconName::Plus)
                                    .label(s.add_mount_point())
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_add_dialog(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("empty-import-btn")
                                    .outline()
                                    .icon(IconName::Import)
                                    .label(s.import_config())
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.import_yaml_via_picker(window, cx);
                                    })),
                            ),
                    )
                })
                .into_any_element();
        };

        let mp = mp.clone();
        let is_busy = self.busy_ids.contains(&mp.id);
        let runtime = self.runtime_stats.get(&mp.id).cloned();
        let resolved = resolve_path(&mp.local_path, None);
        let shell_cmd = build_mount_command(&mp, &resolved);

        let mp_for_edit = mp.clone();
        let mp_for_export = mp.clone();
        let id_for_delete = mp.id.clone();
        let name_for_delete = mp.name.clone();
        let id_for_toggle = mp.id.clone();
        let path_for_finder = mp.local_path.clone();
        let cmd_for_copy = shell_cmd.clone();

        let status_badge = h_flex()
            .px_2p5()
            .py_1()
            .rounded_full()
            .items_center()
            .gap_1p5()
            .bg(if mp.is_mounted {
                cx.theme().green.opacity(0.14)
            } else {
                cx.theme().secondary
            })
            .child(div().size(px(7.)).rounded_full().bg(if mp.is_mounted {
                cx.theme().green
            } else {
                cx.theme().muted_foreground.opacity(0.5)
            }))
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(if mp.is_mounted {
                        cx.theme().green
                    } else {
                        cx.theme().muted_foreground
                    })
                    .child(if mp.is_mounted {
                        s.mounted_status()
                    } else {
                        s.disconnected_status()
                    }),
            );

        let hero_card = v_flex()
            .w_full()
            .p_5()
            .gap_4()
            .rounded(px(12.))
            .border_1()
            .border_color(cx.theme().border)
            .border_t_2()
            .bg(cx.theme().background)
            .shadow_xs()
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .justify_between()
                    .gap_4()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1p5()
                            .child(
                                h_flex().items_center().gap_2().child(status_badge).child(
                                    Tag::secondary()
                                        .small()
                                        .child(format!("NFSv{}", mp.nfs_version)),
                                ),
                            )
                            .child(
                                div()
                                    .text_xl()
                                    .font_bold()
                                    .truncate()
                                    .text_color(cx.theme().foreground)
                                    .child(mp.name.clone()),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .truncate()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("{}:{}", mp.server_address, mp.server_path)),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap_1p5()
                            .child(
                                ghost_icon_button(
                                    ("edit-btn", idx),
                                    IconName::Pencil,
                                    IconButtonTone::Normal,
                                    cx,
                                )
                                .small()
                                .tooltip(format!("{} (⌘E)", s.edit_settings()))
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.open_edit_dialog(mp_for_edit.clone(), window, cx);
                                    },
                                )),
                            )
                            .child(
                                ghost_icon_button(
                                    ("export-json-btn", idx),
                                    IconName::FileOutput,
                                    IconButtonTone::Normal,
                                    cx,
                                )
                                .small()
                                .tooltip(s.export_config())
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.export_single_json(mp_for_export.clone(), window, cx);
                                    },
                                )),
                            )
                            .child(
                                ghost_icon_button(
                                    ("delete-btn", idx),
                                    IconName::Trash,
                                    IconButtonTone::Danger,
                                    cx,
                                )
                                .small()
                                .tooltip(s.delete())
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.confirm_delete(
                                            id_for_delete.clone(),
                                            name_for_delete.clone(),
                                            window,
                                            cx,
                                        );
                                    },
                                )),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_2p5()
                    .child(
                        Button::new(("toggle-mount-btn", idx))
                            .with_variant(if mp.is_mounted {
                                ButtonVariant::Secondary
                            } else {
                                ButtonVariant::Primary
                            })
                            .label(if mp.is_mounted {
                                s.unmount()
                            } else {
                                s.mount()
                            })
                            .loading(is_busy)
                            .disabled(is_busy)
                            .cursor_pointer()
                            .tooltip("⌘M")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.toggle_mount(id_for_toggle.clone(), window, cx);
                            })),
                    )
                    .child({
                        let btn = Button::new(("finder-btn", idx))
                            .outline()
                            .icon(IconName::FolderOpen)
                            .label(s.open_in_finder())
                            .disabled(!mp.is_mounted)
                            .tooltip("⌘O")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let s = this.strings();
                                if let Err(err) = NfsService::open_in_finder(&path_for_finder) {
                                    window.push_notification(
                                        Notification::error(s.error(&err.to_string())),
                                        cx,
                                    );
                                }
                            }));
                        if mp.is_mounted {
                            btn.cursor_pointer()
                        } else {
                            btn
                        }
                    }),
            );

        let flow_strip = h_flex()
            .w_full()
            .p_3p5()
            .rounded(px(10.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(s.server_address()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .truncate()
                            .child(format!("{}:{}", mp.server_address, mp.server_path)),
                    ),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .px_2()
                    .py_1()
                    .rounded(px(6.))
                    .bg(cx.theme().secondary)
                    .items_center()
                    .gap_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("NFSv{}", mp.nfs_version))
                    .child(Icon::new(IconName::ArrowRight).xsmall()),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(s.local_path()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .truncate()
                            .child(resolved.clone()),
                    ),
            );

        let storage_card = runtime.as_ref().and_then(|rt| rt.space_stats).map(|stats| {
            let used = format_bytes(stats.used_bytes);
            let free = format_bytes(stats.available_bytes);
            let total = format_bytes(stats.total_bytes);
            let pct = stats.used_percent.round() as u32;
            v_flex()
                .w_full()
                .p_4()
                .gap_2p5()
                .rounded(px(10.))
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Icon::new(IconName::HardDrive)
                                        .small()
                                        .text_color(cx.theme().blue),
                                )
                                .child(div().text_sm().font_semibold().child(s.storage_capacity())),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(s.storage_usage_summary(&used, &free, &total, pct)),
                        ),
                )
                .child(
                    Progress::new("storage-progress")
                        .value(stats.used_percent)
                        .color(if stats.used_percent > 90.0 {
                            cx.theme().red
                        } else {
                            cx.theme().blue
                        }),
                )
        });

        let details_card = v_flex()
            .w_full()
            .p_4()
            .gap_2p5()
            .rounded(px(10.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .text_color(cx.theme().foreground)
                    .child(s.connection_details()),
            )
            .child(detail_row(s.server_address(), &mp.server_address, cx))
            .child(detail_row(s.server_path(), &mp.server_path, cx))
            .child(detail_row(s.local_path(), &mp.local_path, cx))
            .when(resolved != mp.local_path, |this| {
                this.child(detail_row(s.resolved_local_path(), &resolved, cx))
            })
            .when_some(
                runtime.as_ref().and_then(|rt| rt.mount_options.as_deref()),
                |this, flags| this.child(detail_row(s.mount_options(), flags, cx)),
            );

        let command_card = v_flex()
            .w_full()
            .p_4()
            .gap_2()
            .rounded(px(10.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Icon::new(IconName::Terminal)
                                    .small()
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .child(div().text_sm().font_semibold().child(s.mount_command())),
                    )
                    .child(
                        ghost_icon_button(
                            "copy-mount-cmd-btn",
                            IconName::Copy,
                            IconButtonTone::Normal,
                            cx,
                        )
                        .small()
                        .tooltip(s.copy_command())
                        .on_click(move |_, window, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(cmd_for_copy.clone()));
                            window.push_notification(
                                Notification::success(s.copied_to_clipboard()),
                                cx,
                            );
                        }),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded(px(6.))
                    .bg(cx.theme().secondary)
                    .text_xs()
                    .text_color(cx.theme().foreground)
                    .child(shell_cmd),
            );

        v_flex()
            .size_full()
            .bg(cx.theme().secondary.opacity(0.28))
            .overflow_y_scrollbar()
            .p_5()
            .gap_4()
            .child(hero_card)
            .child(flow_strip)
            .when_some(storage_card, |this, card| this.child(card))
            .child(details_card)
            .child(command_card)
            .into_any_element()
    }
}

fn render_insertion_gap(active: bool, cx: &App) -> impl IntoElement {
    if active {
        h_flex()
            .w_full()
            .h(px(6.))
            .px_1()
            .items_center()
            .child(
                div()
                    .size(px(7.))
                    .rounded_full()
                    .flex_shrink_0()
                    .bg(cx.theme().drag_border),
            )
            .child(
                div()
                    .flex_1()
                    .h(px(2.))
                    .rounded_full()
                    .bg(cx.theme().drag_border),
            )
            .into_any_element()
    } else {
        div().w_full().h(px(4.)).into_any_element()
    }
}

fn detail_row(label: &str, value: &str, cx: &App) -> impl IntoElement {
    h_flex()
        .w_full()
        .items_center()
        .gap_3()
        .py_0p5()
        .text_sm()
        .child(
            div()
                .w(px(140.))
                .flex_shrink_0()
                .text_color(cx.theme().muted_foreground)
                .child(label.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_medium()
                .text_color(cx.theme().foreground)
                .child(value.to_string()),
        )
}

trait WhenExt: Sized {
    fn when(self, cond: bool, f: impl FnOnce(Self) -> Self) -> Self;
    fn when_some<T>(self, option: Option<T>, f: impl FnOnce(Self, T) -> Self) -> Self;
}

impl<E> WhenExt for E {
    fn when(self, cond: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if cond { f(self) } else { self }
    }

    fn when_some<T>(self, option: Option<T>, f: impl FnOnce(Self, T) -> Self) -> Self {
        if let Some(val) = option {
            f(self, val)
        } else {
            self
        }
    }
}

impl Render for NfsStationView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !cx.has_active_drag()
            && (self.drop_insertion_slot.is_some() || self.dragging_index.is_some())
        {
            self.drop_insertion_slot = None;
            self.dragging_index = None;
        }

        v_flex()
            .id("nfs-workspace")
            .key_context("NfsWorkspace")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|this, _: &NewMount, window, cx| {
                this.open_add_dialog(window, cx);
            }))
            .on_action(cx.listener(|this, _: &RefreshAll, _, cx| {
                this.refresh_all_mount_statuses(cx);
            }))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                this.search_input.focus_handle(cx).focus(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                let s = this.strings();
                let weak = cx.entity().downgrade();
                open_settings_dialog(weak, s, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectPrev, _, cx| {
                this.move_selection(-1, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                this.move_selection(1, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleSelectedMount, window, cx| {
                if let Some((_, mp)) = this.selected_entry() {
                    let id = mp.id.clone();
                    this.toggle_mount(id, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &OpenSelectedFinder, window, cx| {
                if let Some((_, mp)) = this.selected_entry()
                    && mp.is_mounted
                {
                    let s = this.strings();
                    if let Err(err) = NfsService::open_in_finder(&mp.local_path) {
                        window
                            .push_notification(Notification::error(s.error(&err.to_string())), cx);
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &EditSelected, window, cx| {
                if let Some((_, mp)) = this.selected_entry() {
                    this.open_edit_dialog(mp.clone(), window, cx);
                }
            }))
            .child(self.render_title_bar(cx))
            .child(
                div().flex_1().min_h_0().w_full().child(
                    h_resizable("workspace-split")
                        .child(
                            resizable_panel()
                                .size(px(300.))
                                .size_range(px(230.)..px(460.))
                                .child(self.render_sidebar(cx)),
                        )
                        .child(resizable_panel().child(self.render_inspector(cx))),
                ),
            )
    }
}
