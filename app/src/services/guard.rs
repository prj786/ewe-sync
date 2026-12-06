//! Until the switch (docs/SYNC-LIBEWE.md, phase 4) `ewe-sync-next` can be
//! started on a desktop where the installed ewe Sync already runs, and the
//! installed one (0.18 and before) takes no runner lock. Two folder runners
//! on the same folders would run the sync engine twice at once, so the new
//! app looks for a running `ewe-sync` first and, finding one, starts no
//! runner of its own (its window still reads everything).

/// The pid of another running ewe Sync (the Tauri `ewe-sync` or another
/// `ewe-sync-next`), if there is one.
pub fn other_ewe_sync() -> Option<u32> {
    let me = std::process::id();
    let rd = std::fs::read_dir("/proc").ok()?;
    for e in rd.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        if pid == me {
            continue;
        }
        // comm is the first 15 bytes of the program's name
        let Ok(comm) = std::fs::read_to_string(e.path().join("comm")) else {
            continue;
        };
        if matches!(comm.trim(), "ewe-sync" | "ewe-sync-next") {
            return Some(pid);
        }
    }
    None
}
