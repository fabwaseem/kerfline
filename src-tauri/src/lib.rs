// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

pub mod commands;
pub mod db;
pub mod desk;
pub mod error;
pub mod print;
mod proto;
mod sample;
#[cfg(windows)]
mod snap;
pub mod state;
#[cfg(test)]
mod tests;
pub mod updates;

use std::path::PathBuf;
use tauri::Manager;
use tauri_specta::{Builder, collect_commands};

fn ipc() -> Builder<tauri::Wry> {
    use commands::*;
    Builder::<tauri::Wry>::new()
        .dangerously_cast_bigints_to_number()
        .commands(collect_commands![
            boot,
            set_theme,
            set_view,
            begin,
            save_setup,
            open_workspace,
            reset_sample,
            jobs,
            job,
            new_job,
            save_job,
            copy_job,
            delete_thing,
            set_progress,
            finish_job,
            reopen_job,
            plan_job,
            stop_planning,
            bench,
            replan,
            take_replan,
            go_back,
            compare,
            take_aim,
            join_jobs,
            costs,
            room,
            save_material,
            save_offcut,
            save_tape,
            read_table,
            choose_table,
            drop_table,
            table_parts,
            build_template,
            preview,
            save_pdf,
            open_pdf,
            printers,
            print_pages,
            export_job,
            reveal,
            open_data_folder,
            open_author,
            open_source_code,
            open_licence,
            open_notices,
            export_all,
            restore_all,
            stay_awake,
            updates::check_for_update,
            updates::install_update,
        ])
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // Tests point this at a folder of their own.
    let test_dir = std::env::var_os("KERFLINE_DATA_DIR").map(PathBuf::from);
    let root = match &test_dir {
        Some(d) => d.clone(),
        None => app.path().app_local_data_dir()?,
    };
    std::fs::create_dir_all(&root)?;
    let native = || Box::new(desk::Native(app.handle().clone()));
    #[cfg(debug_assertions)]
    let desk: Box<dyn desk::Desk> = if test_dir.is_some() {
        Box::new(desk::Scripted(root.clone()))
    } else {
        native()
    };
    #[cfg(not(debug_assertions))]
    let desk: Box<dyn desk::Desk> = native();
    app.manage(state::AppState::new(root, desk)?);
    #[cfg(target_os = "macos")]
    menu(app)?;
    if let Some(w) = app.get_webview_window("main") {
        #[cfg(windows)]
        snap::install(&w);
        // The page shows the window once it has drawn. If it never does, show it anyway.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(4));
            let _ = w.show();
            // The system can fail to start the browser part. Say so rather than show an empty window.
            std::thread::sleep(std::time::Duration::from_secs(26));
            if !commands::STARTED.load(std::sync::atomic::Ordering::Relaxed) {
                tell(if cfg!(windows) {
                    "Kerfline could not draw its window. Your jobs are safe.\n\nStart it again. If this keeps happening, restart Windows or repair Microsoft Edge WebView2 in Settings > Apps."
                } else {
                    "Kerfline could not draw its window. Your jobs are safe.\n\nStart it again. If this keeps happening, restart the computer."
                });
                std::process::exit(1);
            }
        });
    }
    Ok(())
}

pub fn run() {
    use tauri_plugin_window_state::StateFlags;
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .init();
    let ipc = ipc();
    let mut app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                // Restoring "visible" would show an empty window before the page has drawn.
                .with_state_flags(
                    StateFlags::all() & !StateFlags::VISIBLE & !StateFlags::DECORATIONS,
                )
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init());
    if updates::enabled() {
        app = app.plugin(updates::plugin());
    }
    let ran = app
        .register_asynchronous_uri_scheme_protocol("kf", |ctx, req, out| {
            let app = ctx.app_handle().clone();
            // Drawing a page takes a moment, so it never runs on the window's thread.
            std::thread::spawn(move || {
                let u = req.uri();
                out.respond(proto::serve(&app.state::<state::AppState>(), u.path(), u.query().unwrap_or_default()));
            });
        })
        .invoke_handler(ipc.invoke_handler())
        .setup(|app| {
            if let Err(e) = setup(app) {
                tell(&format!(
                    "Kerfline could not start. {e}\n\nCheck that the drive has free space and that you can write to your own data folder, then start it again."
                ));
                return Err(e);
            }
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = ran {
        tracing::error!("stopped: {e}");
    }
}

/// A plain message box, for the one moment when there is no window yet.
fn tell(text: &str) {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        use windows::core::{HSTRING, w};
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(text),
                w!("Kerfline"),
                MB_OK | MB_ICONERROR,
            )
        };
    }
    #[cfg(not(windows))]
    {
        eprintln!("{text}");
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Kerfline")
            .set_description(text)
            .show();
    }
}

/// The menu bar of macOS. It has no Undo of its own, because that would take Cmd+Z away from the
/// parts list, and Quit closes the window so that unsaved changes are kept.
#[cfg(target_os = "macos")]
fn menu(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
    let quit = MenuItemBuilder::with_id("quit", "Quit Kerfline").accelerator("Cmd+Q").build(app)?;
    let own = SubmenuBuilder::new(app, "Kerfline")
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .item(&quit)
        .build()?;
    let edit = SubmenuBuilder::new(app, "Edit").cut().copy().paste().select_all().build()?;
    let window = SubmenuBuilder::new(app, "Window").minimize().fullscreen().close_window().build()?;
    app.set_menu(MenuBuilder::new(app).items(&[&own, &edit, &window]).build()?)?;
    app.on_menu_event(|app, e| {
        if e.id() == "quit"
            && let Some(w) = app.get_webview_window("main")
        {
            let _ = w.close();
        }
    });
    Ok(())
}
