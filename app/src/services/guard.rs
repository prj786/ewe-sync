//! Until the switch (docs/SYNC-LIBEWE.md, phase 4) `ewe-sync-next` can be
//! started on a desktop where the installed ewe Sync already runs, and the
//! installed one (0.18 and before) takes no runner lock. Two folder runners
//! on the same folders would run the sync engine twice at once, so the new
//! app looks for a running `ewe-sync` first and, finding one, starts no
//! runner of its own (`Service::stay_passive`: its window still reads
//! everything) — one that keeps the same state folder: a sealed-off shot's
//! process beside the person's session keeps nothing of theirs. This file goes at the switch: then every ewe Sync takes the
//! runner lock, which says the same thing for any process however it was
//! started.

/// The pid of another running ewe Sync (the Tauri `ewe-sync` or another
/// `ewe-sync-next`) that keeps the folders, if there is one. A one-shot run
/// (`--status`, `--check`, `--version`: support, ewe browser, a login
/// script) prints and exits, keeps nothing and is not one.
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
        if !matches!(comm.trim(), "ewe-sync" | "ewe-sync-next") {
            continue;
        }
        let Ok(raw) = std::fs::read(e.path().join("cmdline")) else {
            continue;
        };
        let argv: Vec<String> = raw
            .split(|b| *b == 0)
            .filter(|a| !a.is_empty())
            .map(|a| String::from_utf8_lossy(a).into_owned())
            .collect();
        if !keeps_folders(&argv) {
            continue;
        }
        // another home's ewe Sync keeps another home's folders (a sealed-off
        // shot or test beside the person's session): only one that keeps
        // the same state folder counts. Unreadable, it counts.
        let mine = sync_core::tools::state_dir();
        match std::fs::read(e.path().join("environ")) {
            Ok(env) if state_dir_of(&env).is_some_and(|theirs| theirs != mine) => continue,
            _ => return Some(pid),
        }
    }
    None
}

/// The `~/.local/state/ewe` a process with this environment (`/proc/<pid>/
/// environ`: NUL-separated `KEY=value`) keeps its state in — what
/// `sync_core::tools::state_dir` says inside it.
pub fn state_dir_of(environ: &[u8]) -> Option<std::path::PathBuf> {
    let var = |key: &str| {
        environ
            .split(|b| *b == 0)
            .filter_map(|kv| std::str::from_utf8(kv).ok())
            .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from)
    };
    let base = var("XDG_STATE_HOME").or_else(|| var("HOME").map(|h| h.join(".local/state")))?;
    Some(base.join("ewe"))
}

/// Whether a process started with `argv` (its program first) stays and
/// keeps the folders: anything but a one-shot flag does.
pub fn keeps_folders(argv: &[String]) -> bool {
    !argv
        .iter()
        .skip(1)
        .any(|a| matches!(a.as_str(), "--status" | "--check" | "--version"))
}

#[cfg(test)]
mod tests {
    use super::{keeps_folders, state_dir_of};
    use std::path::PathBuf;

    #[test]
    fn another_home_keeps_other_folders() {
        let env = b"PATH=/usr/bin\0HOME=/home/sam\0LANG=C\0";
        assert_eq!(
            state_dir_of(env),
            Some(PathBuf::from("/home/sam/.local/state/ewe"))
        );
        let env = b"HOME=/home/sam\0XDG_STATE_HOME=/tmp/shot/state\0";
        assert_eq!(
            state_dir_of(env),
            Some(PathBuf::from("/tmp/shot/state/ewe"))
        );
        // a key that only starts like HOME is not HOME
        assert_eq!(state_dir_of(b"HOMEDIR=/x\0"), None);
        assert_eq!(state_dir_of(b""), None);
    }

    fn argv(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn one_shot_runs_keep_nothing() {
        assert!(keeps_folders(&argv(&["/usr/bin/ewe-sync", "--hidden"])));
        assert!(keeps_folders(&argv(&["ewe-sync"])));
        assert!(keeps_folders(&argv(&["ewe-sync", "--pane", "folders"])));
        assert!(!keeps_folders(&argv(&["ewe-sync", "--status"])));
        assert!(!keeps_folders(&argv(&["/usr/bin/ewe-sync", "--check"])));
        assert!(!keeps_folders(&argv(&["ewe-sync-next", "--version"])));
        // a folder that happens to be named like a flag is a value, not a flag
        assert!(keeps_folders(&argv(&[
            "ewe-sync",
            "--add-folder=/home/u/--status"
        ])));
    }
}
