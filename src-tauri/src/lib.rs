//! ewe Sync's Tauri app: the window (a WebKit page) over `ewe-sync-core`.
//! Until the switch to the libewe app (docs/SYNC-LIBEWE.md) the package still
//! ships this; the back end itself lives in crates/sync-core.

mod commands;
mod crash;
mod page;
mod pointer;
mod tray;

use std::sync::{Arc, Mutex};

use serde_json::Value;
use sync_core::{overview, Event, Service};
use tauri::{Emitter, Manager, RunEvent};

/// `ewe-sync --hidden` (the autostart unit): no window until the user asks.
/// `ewe-sync --check`: print the self-check JSON and exit.
/// `ewe-sync --status`: the folder snapshot other apps read, one JSON line.
/// `--pane <id>` / `--add-folder <path>`: open the window there (a second
/// launch forwards them to the running app).
pub fn run() {
    crash::log_panics();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--check") {
        let v = sync_core::rt::block_on(sync_core::cloud::self_check());
        println!("{v}");
        std::process::exit(if v["ok"].as_bool().unwrap_or(false) {
            0
        } else {
            1
        });
    }
    if args.iter().any(|a| a == "--status") {
        println!("{}", overview::status_line());
        std::process::exit(0);
    }
    let link = overview::parse_deep_link(&args);
    let hidden = args.iter().any(|a| a == "--hidden") && link.is_none();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            // a second launch (the launcher, the shell, the file manager's
            // "Keep in your account…") brings the window back, on its pane
            let rest: Vec<String> = argv.into_iter().skip(1).collect();
            if let Some(l) = overview::parse_deep_link(&rest) {
                page::deliver(app, l);
            }
            tray::show_main(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(page::DeepLink(Mutex::new(link)))
        .setup(move |app| {
            // the back end's events become the page's events; "show" (the
            // conflict notification's "Choose which to keep") opens the window
            let handle = app.handle().clone();
            let emit: sync_core::Emit = Arc::new(move |ev: Event| match ev.name {
                "show" => {
                    page::deliver(&handle, ev.payload);
                    tray::show_main(&handle);
                }
                name => {
                    let _ = handle.emit::<Value>(name, ev.payload);
                }
            });
            // the bar's glyph and the folder runner live for the app's lifetime
            let svc = Service::new(emit);
            app.manage(svc.clone());
            if !svc.start() {
                eprintln!("ewe-sync: another process runs the folders; this one reads");
            }
            if !hidden {
                tray::show_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(tray::on_window_event)
        .invoke_handler(tauri::generate_handler![
            page::de_prefs,
            page::theme_tokens,
            page::take_deep_link,
            commands::cloud_status,
            commands::cloud_login,
            commands::cloud_logout,
            commands::cloud_avatar,
            commands::keyring_reset,
            commands::session_logout,
            commands::conf_sync_status,
            commands::conf_push,
            commands::conf_restore,
            commands::conf_get_cmd,
            commands::conf_set_cmd,
            commands::shell_poke_cmd,
            commands::machines_list,
            commands::machines_write,
            commands::this_machine,
            commands::folders_list,
            commands::folders_set,
            commands::folders_run,
            commands::folders_run_all,
            commands::folders_local_override,
            commands::folders_resolve,
            commands::folders_pause,
            commands::folders_takeover,
            commands::folders_suggest,
            commands::folder_size,
            commands::remote_list,
            commands::folder_open,
            commands::browser_status,
            commands::safe_status,
            commands::open_safe,
            commands::sync_everything,
            commands::restore_preview,
            commands::restore_everything,
            commands::after_sign_in,
            commands::after_sign_out,
            commands::mail_status,
            commands::mail_login,
            commands::mail_logout,
            commands::mail_unseen,
            commands::mail_accounts,
            commands::mail_autoconfig,
            commands::mail_set_name,
            commands::google_client_info,
            commands::google_status,
            commands::google_login,
            commands::google_logout,
        ])
        .build(tauri::generate_context!())
        .expect("error while building ewe-sync");

    app.run(|_app, event| {
        // Closing the window destroys it (its page with it) — but the app
        // lives for the session: the folder runner's triggers and the bar's
        // state machine stay. Only an explicit exit (`code` set) ends it.
        if let RunEvent::ExitRequested {
            api, code: None, ..
        } = &event
        {
            api.prevent_exit();
        }
    });
}
