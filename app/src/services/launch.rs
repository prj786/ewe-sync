//! The launch flags, the contract the Tauri app (0.18 and before: lib.rs and
//! overview.rs `parse_deep_link`) set and callers keep, plus the shot flags:
//!
//! - `--hidden` — the autostart unit: no window, the bar feed and the folder
//!   runner only (ignored when a pane or a folder is asked for)
//! - `--pane <id>` / `--pane=<id>` — open on a pane: overview, folders,
//!   machine, machines, account, mail, google (public: the shell, ewe Settings
//!   and ewe Files open them)
//! - `--add-folder <path>` — open Folders with that folder ready to add (ewe
//!   Files' "Keep in your account…")
//! - `--status`, `--check` — printed by `main` before the window runtime starts
//! - `--shot=<scene>`, `--mock=<query>`, `--shot-width=`, `--shot-height=` —
//!   for `scripts/shot.sh` (docs/SYNC-LIBEWE.md, "Shots")

use ewe::app::Args;
use ewe::iced::Size;

use crate::app::Pane;

/// What a launch asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Launch {
    pub hidden: bool,
    /// The pane to open, from `--pane` or `--add-folder`.
    pub pane: Option<Pane>,
    /// The folder to add (`--add-folder`), an absolute path without `..`.
    pub add_folder: Option<String>,
    /// A `--shot=` scene.
    pub shot: Option<String>,
    /// The mock's query (`--mock=` or the scene's).
    pub mock: Option<String>,
    /// The root's size for a shot (a narrow window inside cage's output).
    pub shot_size: Option<Size>,
}

impl Launch {
    pub fn parse(args: &Args) -> Launch {
        // the same reading as the old app's parse_deep_link: both spellings,
        // an unknown pane is no pane, an add opens Folders whatever was asked
        let link = sync_core::overview::parse_deep_link(&args.raw);
        let add_folder = link
            .as_ref()
            .and_then(|l| l["add_folder"].as_str().map(String::from));
        let pane = link
            .as_ref()
            .and_then(|l| l["pane"].as_str())
            .and_then(Pane::from_id);
        let shot = args.value("--shot").map(String::from);
        let scene_mock = shot
            .as_deref()
            .and_then(|s| crate::app::scene(s))
            .map(|(_, q, _)| q.to_string());
        let mock = args.value("--mock").map(String::from).or(scene_mock);
        let pane = pane.or_else(|| {
            shot.as_deref()
                .and_then(crate::app::scene)
                .map(|(p, _, _)| p)
        });
        let num = |f: &str| {
            args.value(f)
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|v| *v > 0.0)
        };
        let shot_size = match (num("--shot-width"), num("--shot-height")) {
            (None, None) => None,
            (w, h) => Some(Size::new(
                w.unwrap_or(f32::INFINITY),
                h.unwrap_or(f32::INFINITY),
            )),
        };
        Launch {
            hidden: args.has("--hidden") && link.is_none(),
            pane,
            add_folder,
            shot,
            mock,
            shot_size,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn args(v: &[&str]) -> Args {
        Args::parse(
            v.iter().map(|s| s.to_string()).collect(),
            PathBuf::from("/"),
        )
    }

    #[test]
    fn the_old_flags_read_the_same() {
        assert!(Launch::parse(&args(&["--hidden"])).hidden);
        assert_eq!(
            Launch::parse(&args(&["--pane", "machines"])).pane,
            Some(Pane::Machines)
        );
        assert_eq!(
            Launch::parse(&args(&["--pane=folders"])).pane,
            Some(Pane::Folders)
        );
        // a pane wins over --hidden: the window opens
        let l = Launch::parse(&args(&["--hidden", "--pane", "account"]));
        assert!(!l.hidden);
        assert_eq!(l.pane, Some(Pane::Account));
        // an add opens Folders, whatever pane was asked for
        let l = Launch::parse(&args(&[
            "--pane",
            "account",
            "--add-folder",
            "/home/u/Work",
        ]));
        assert_eq!(
            (l.pane, l.add_folder.as_deref()),
            (Some(Pane::Folders), Some("/home/u/Work"))
        );
        assert_eq!(Launch::parse(&args(&["--pane", "nope"])).pane, None);
        assert_eq!(
            Launch::parse(&args(&["--add-folder", "/home/u/../etc"])).add_folder,
            None
        );
    }

    #[test]
    fn a_scene_brings_its_pane_and_its_mock() {
        let l = Launch::parse(&args(&["--shot=machines-empty"]));
        assert_eq!(l.pane, Some(Pane::Machines));
        assert_eq!(l.mock.as_deref(), Some("machines=0"));
        let l = Launch::parse(&args(&["--shot=overview", "--shot-width=600"]));
        assert_eq!(l.shot_size.map(|s| s.width), Some(600.0));
    }
}
