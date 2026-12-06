//! ewe Sync on libewe. `ewe-sync-next --version` prints JSON (libewe);
//! `--status` and `--check` print theirs and exit before any window code runs,
//! as the Tauri app did. See docs/SYNC-LIBEWE.md for the flags and scenes.

fn main() -> ewe::iced::Result {
    ewe_sync::trace::mark("main");
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `--check`: the tools, the account, the sync status, the machines (support
    // and the smoke test); exit 1 when a tool is missing, as before
    if args.iter().any(|a| a == "--check") {
        let v = sync_core::rt::block_on(sync_core::cloud::self_check());
        println!("{v}");
        std::process::exit(if v["ok"].as_bool().unwrap_or(false) {
            0
        } else {
            1
        });
    }
    // `--status`: the snapshot other apps read, one JSON line, exit 0 (rule 5)
    if args.iter().any(|a| a == "--status") {
        println!("{}", sync_core::overview::status_line());
        std::process::exit(0);
    }
    // The software renderer unless the environment chose one: ewe Files
    // measured it 2.5× faster to start and a third of the memory of wgpu for a
    // window of text and glyphs (ewe-apps docs/FILES-LIBEWE.md, "Renderer").
    if std::env::var_os("ICED_BACKEND").is_none() {
        // SAFETY: the first thing main does with the environment, before any
        // thread exists (the back end's runtime starts later, in the app).
        unsafe { std::env::set_var("ICED_BACKEND", "tiny-skia") };
    }
    ewe::app::run::<ewe_sync::SyncApp>()
}
