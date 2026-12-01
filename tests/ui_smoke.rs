use gpui_kit::component::{ActiveTheme as _, WindowExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Entity, TestAppContext, px, size};
use nfs_station::i18n::Locale;
use nfs_station::model::MountPoint;
use nfs_station::storage::{AppConfig, AppThemeMode, ConfigStore};
use nfs_station::ui::app_view::NfsStationView;
use nfs_station::ui::{bind_app_keys, install_app_theme};

#[gpui_kit::test]
fn modern_workspace_selection_and_dialogs_work(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        install_app_theme(cx);
        bind_app_keys(cx);
    });

    let temp_dir = std::env::temp_dir().join(format!(
        "nfs_station_ui_test_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let store = ConfigStore::with_path(temp_dir.join("config.json"));
    store
        .save(&AppConfig {
            mount_points: vec![
                MountPoint {
                    id: "mp-1".into(),
                    name: "MediaNAS".into(),
                    server_address: "192.168.1.10".into(),
                    server_path: "/srv/media".into(),
                    local_path: "/tmp/nfs_media".into(),
                    is_mounted: false,
                    nfs_version: 4,
                },
                MountPoint {
                    id: "mp-2".into(),
                    name: "BackupNAS".into(),
                    server_address: "192.168.1.20".into(),
                    server_path: "/srv/backup".into(),
                    local_path: "/tmp/nfs_backup".into(),
                    is_mounted: false,
                    nfs_version: 3,
                },
            ],
            theme_mode: AppThemeMode::System,
            locale: Some(Locale::En),
        })
        .expect("seed config");

    let mut view_handle: Option<Entity<NfsStationView>> = None;
    let (_, visual_cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| NfsStationView::new_with_store(store, window, cx));
        view_handle = Some(view.clone());
        gpui_kit::base::Root::new(view, window, cx)
    });

    visual_cx.simulate_resize(size(px(920.), px(600.)));
    visual_cx.update(|window, cx| window.render_frame(cx));

    let view = view_handle.expect("view initialized");
    visual_cx.update(|_, cx| {
        assert_eq!(view.read(cx).selected_id(), Some("mp-1"));
    });

    // Click second row in sidebar and verify inspector switches to mp-2.
    visual_cx.update(|window, cx| window.click(("mount-row", 1usize), cx));
    visual_cx.run_until_parked();
    visual_cx.update(|window, cx| window.render_frame(cx));
    visual_cx.update(|window, cx| {
        assert_eq!(view.read(cx).selected_id(), Some("mp-2"));
        window.find("copy-mount-cmd-btn");
        window.find(("edit-btn", 1usize));
    });

    // Drag first item's handle onto the bottom half of second row -> reorders [mp-2, mp-1].
    visual_cx.update(|window, cx| {
        let from = window.find(("drag-handle", 0usize)).bounds().center();
        let row1 = window.find(("mount-row", 1usize)).bounds();
        let to = gpui_kit::point(row1.center().x, row1.bottom() - px(4.));
        window.drag(from, to, cx);
    });
    visual_cx.run_until_parked();
    visual_cx.update(|window, cx| window.render_frame(cx));
    visual_cx.update(|_, cx| {
        let ids: Vec<&str> = view
            .read(cx)
            .mount_points()
            .iter()
            .map(|m| m.id.as_str())
            .collect();
        assert_eq!(ids, vec!["mp-2", "mp-1"]);
    });

    // Click Settings button in TitleBar.
    visual_cx.update(|window, cx| window.click("settings-btn", cx));
    visual_cx.run_until_parked();
    visual_cx.update(|window, cx| window.render_frame(cx));
    assert!(
        visual_cx.update(|window, cx| window.has_active_dialog(cx)),
        "settings dialog should be open"
    );

    // Switch theme to Dark and language to Korean inside Settings dialog.
    visual_cx.update(|window, cx| window.within("theme-radio-group").click(2usize, cx));
    visual_cx.run_until_parked();
    visual_cx.update(|window, cx| window.within("locale-radio-group").click(2usize, cx));
    visual_cx.run_until_parked();

    visual_cx.update(|_, cx| {
        let state = view.read(cx);
        assert_eq!(state.theme_mode(), AppThemeMode::Dark);
        assert_eq!(state.configured_locale(), Some(Locale::Ko));
        assert_eq!(cx.theme().theme_name().as_ref(), "Brick & Cloud Dark");
    });

    // Verify Settings Confirm button and sudoers copy button exist, then close.
    visual_cx.update(|window, cx| {
        window.find("copy-sudoers-btn");
        window.find("settings-dialog-ok");
        window.click("settings-dialog-ok", cx);
    });
    visual_cx.run_until_parked();
    visual_cx.update(|window, cx| window.render_frame(cx));
    assert!(
        !visual_cx.update(|window, cx| window.has_active_dialog(cx)),
        "settings dialog should close after clicking Confirm"
    );

    // Click Add Mount Point button.
    visual_cx.update(|window, cx| window.click("add-mount-btn", cx));
    visual_cx.run_until_parked();
    visual_cx.update(|window, cx| window.render_frame(cx));
    assert!(
        visual_cx.update(|window, cx| window.has_active_dialog(cx)),
        "add mount point dialog should be open"
    );

    visual_cx.update(|window, _| {
        let import_bounds = window.find("import-single-json").bounds();
        let close_bounds = window.find("close").bounds();
        assert!(
            import_bounds.right() <= close_bounds.left(),
            "import button ({import_bounds:?}) overlaps close button ({close_bounds:?})"
        );
        window.find("mount-dialog-ok");
        window.find("mount-dialog-cancel");
    });

    // Validation keeps dialog open on empty submit.
    visual_cx.update(|window, cx| window.click("mount-dialog-ok", cx));
    visual_cx.run_until_parked();
    visual_cx.update(|window, cx| window.render_frame(cx));
    assert!(
        visual_cx.update(|window, cx| window.has_active_dialog(cx)),
        "add dialog should stay open on validation error"
    );

    visual_cx.update(|window, cx| window.click("mount-dialog-cancel", cx));
    visual_cx.run_until_parked();
    visual_cx.update(|window, cx| window.render_frame(cx));
    assert!(
        !visual_cx.update(|window, cx| window.has_active_dialog(cx)),
        "add dialog should close after clicking Cancel"
    );

    // Edit selected mount point (mp-2 is now at index 0 after drag reorder).
    visual_cx.update(|window, cx| window.click(("edit-btn", 0usize), cx));
    visual_cx.run_until_parked();
    visual_cx.update(|window, cx| window.render_frame(cx));
    assert!(
        visual_cx.update(|window, cx| window.has_active_dialog(cx)),
        "edit mount point dialog should be open"
    );

    visual_cx.update(|window, _| {
        let export_bounds = window.find("export-single-json").bounds();
        let close_bounds = window.find("close").bounds();
        assert!(
            export_bounds.right() <= close_bounds.left(),
            "export button ({export_bounds:?}) overlaps close button ({close_bounds:?})"
        );
    });
    visual_cx.update(|window, cx| window.click("mount-dialog-ok", cx));
    visual_cx.run_until_parked();
    visual_cx.update(|window, cx| window.render_frame(cx));
    assert!(
        !visual_cx.update(|window, cx| window.has_active_dialog(cx)),
        "edit dialog should close after clicking Confirm"
    );

    // Delete dialog opens for selected item.
    visual_cx.update(|window, cx| window.click(("delete-btn", 0usize), cx));
    visual_cx.run_until_parked();
    visual_cx.update(|window, cx| window.render_frame(cx));
    assert!(
        visual_cx.update(|window, cx| window.has_active_dialog(cx)),
        "delete confirmation alert dialog should be open"
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}
