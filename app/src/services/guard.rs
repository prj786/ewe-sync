//! An ewe Sync from before 0.19 (the Tauri app) takes no runner lock, and an
//! update replaces the file on disk but not the process: after `pacman -Syu`
//! 0.18's resident `ewe-sync --hidden` keeps the folders until the session
//! ends. Two folder runners on the same folders would run the sync engine twice
//! at once, so ewe Sync looks for a running `ewe-sync` of another build first
//! and, finding one, starts no runner of its own (`Service::stay_passive`: its
//! window still reads everything, and says to log out to finish the update) —
//! one that keeps the same state folder: a sealed-off shot's process beside the
//! person's session keeps nothing of theirs. A process of this same build is
//! not one: the runner lock and the single instance answer for it (a second
//! launch that has not handed over yet must not turn the first one passive).
//! It can go once no 0.18 can still be running.

use std::sync::atomic::{AtomicBool, Ordering};

static OLDER: AtomicBool = AtomicBool::new(false);

/// This process found an older ewe Sync keeping the folders (the window says
/// so: log out and back in to finish the update).
pub fn note_older() {
    OLDER.store(true, Ordering::Relaxed);
}

/// Whether [`note_older`] was called: this window only reads until the
/// session ends.
pub fn older_running() -> bool {
    OLDER.load(Ordering::Relaxed)
}

/// The pid of a running ewe Sync of another build (0.18's Tauri app, still
/// running after the update) that keeps the folders, if there is one. A
/// one-shot run (`--status`, `--check`, `--version`: support, ewe browser, a
/// login script) prints and exits, keeps nothing and is not one.
pub fn older_ewe_sync() -> Option<u32> {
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
        if comm.trim() != "ewe-sync" {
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
        if let Ok(env) = std::fs::read(e.path().join("environ"))
            && state_dir_of(&env).is_some_and(|theirs| theirs != mine)
        {
            continue;
        }
        if runs_my_binary(pid) {
            continue;
        }
        return Some(pid);
    }
    None
}

/// Whether process `pid` runs the very file this process runs (the same
/// inode: an update writes a new file, and `/proc/<pid>/exe` of a process
/// started before it still points at the old one). Unreadable, it does not.
pub fn runs_my_binary(pid: u32) -> bool {
    use std::os::unix::fs::MetadataExt;
    let (Ok(mine), Ok(theirs)) = (
        std::fs::metadata("/proc/self/exe"),
        std::fs::metadata(format!("/proc/{pid}/exe")),
    ) else {
        return false;
    };
    (mine.dev(), mine.ino()) == (theirs.dev(), theirs.ino())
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
    use super::{keeps_folders, runs_my_binary, state_dir_of};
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
        assert!(!keeps_folders(&argv(&["ewe-sync", "--version"])));
        // a folder that happens to be named like a flag is a value, not a flag
        assert!(keeps_folders(&argv(&[
            "ewe-sync",
            "--add-folder=/home/u/--status"
        ])));
    }

    #[test]
    fn another_build_is_another_file() {
        // this test binary is "this build"; `sleep` is another file
        assert!(runs_my_binary(std::process::id()));
        let mut other = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let same = runs_my_binary(other.id());
        let _ = other.kill();
        let _ = other.wait();
        assert!(!same);
        // a pid that is gone reads as nothing
        assert!(!runs_my_binary(u32::MAX));
    }
}
