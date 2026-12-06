//! The dev mock (`src/lib/devmock.js`) in Rust: canned answers for every
//! command, so the window can be drawn in any state with nothing real behind
//! it — `--shot=<scene>` and `--mock=<query>`. The query takes devmock.js's
//! parameters, so a reference shot of the old page and a shot of this app
//! are the same state:
//!
//! - `state=out` signed out (`keyring=locked|unavailable`, `reason=revoked`)
//! - `conflict=newer|mine|exists` a settings-sync conflict
//! - `scene=new` a new computer whose account holds a backup ("Welcome back");
//!   `scene=first` the first computer (no backup, no folders)
//! - `app=1` the Nextcloud app syncs ~/Nextcloud; `error=1` Documents failed
//!   (the account is full); `conflicts=N` Projects has N conflicts
//! - `offline=1`; `browser=error`; `machines=0`; `syncerror=<text>`
//! - `slow=<command>` that command never answers (the loading states)
//!
//! The data is the devmock's with the owner's own details replaced: no real
//! address, server or host name is ever drawn in a shot.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::backend::{Answer, Cmd};

const SERVER: &str = "https://cloud.example.net";

/// The query, as devmock.js reads `location.search`.
#[derive(Debug, Clone, Default)]
pub struct Params(HashMap<String, String>);

impl Params {
    pub fn parse(q: &str) -> Params {
        Params(
            q.trim_start_matches('?')
                .split('&')
                .filter(|kv| !kv.is_empty())
                .map(|kv| match kv.split_once('=') {
                    Some((k, v)) => (decode(k), decode(v)),
                    None => (decode(kv), String::new()),
                })
                .collect(),
        )
    }
    pub fn get(&self, k: &str) -> Option<&str> {
        self.0.get(k).map(String::as_str)
    }
    fn is(&self, k: &str, v: &str) -> bool {
        self.get(k) == Some(v)
    }
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or(""), 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The mock's state (what the page's handlers kept in `state`).
#[derive(Debug, Clone)]
pub struct Mock {
    params: Params,
    cloud: Value,
    sync: Value,
    folders: Value,
    machines: Value,
}

fn iso(minutes_ago: i64) -> String {
    let t = jiff::Timestamp::now() - jiff::SignedDuration::from_secs(minutes_ago * 60);
    t.to_string()
}

fn now_s() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// The devmock's avatar: a blue disc with an "S".
pub const AVATAR_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 96 96\"><defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#8fbce0\"/><stop offset=\"1\" stop-color=\"#3d6d99\"/></linearGradient></defs><circle cx=\"48\" cy=\"48\" r=\"48\" fill=\"url(#g)\"/><text x=\"48\" y=\"60\" font-family=\"sans-serif\" font-size=\"40\" font-weight=\"600\" fill=\"#fff\" text-anchor=\"middle\">S</text></svg>"; // ewe-lint: allow (the devmock's picture, a fixture, not a look)

impl Mock {
    pub fn new(params: Params) -> Mock {
        let p = &params;
        let signed_out = p.is("state", "out");
        let offline = p.is("offline", "1");
        let n_conflicts: usize = p
            .get("conflicts")
            .and_then(|n| n.parse().ok())
            .filter(|n| *n > 0)
            .unwrap_or(1);
        let conflict_files: Vec<&str> = [
            "notes/plan (conflicted copy 2026-10-31 153000).md",
            "report (conflicted copy 2026-11-01 091512).odt",
            "budget (conflicted copy 2026-11-01 101030).ods",
            "slides/intro (conflicted copy 2026-11-01 111500).odp",
            "todo_conflict-20261101-120000.txt",
        ]
        .into_iter()
        .take(n_conflicts)
        .collect();
        let scene = p.get("scene").unwrap_or("");
        let conflict = if scene == "new" {
            Some("exists")
        } else {
            p.get("conflict")
        };
        let now = now_s();

        let cloud = if signed_out {
            json!({
                "ok": true, "signed_in": false, "keyring": true,
                "keyring_state": p.get("keyring").unwrap_or("ok"),
                "keyring_locked": p.is("keyring", "locked"), "reason": p.get("reason").unwrap_or("")
            })
        } else {
            json!({
                "ok": true, "signed_in": true, "offline": offline, "server": SERVER, "user": "sam",
                "login_name": "sam", "display_name": "Sam", "email": "sam@example.net",
                "quota": { "used": 1288490188u64, "total": 5368709120u64, "relative": 24 },
                "keyring": true, "keyring_state": "ok", "keyring_locked": false
            })
        };
        let mut sync = json!({
            "ok": true, "provider": "nextcloud", "server": SERVER, "folder": "ewe", "enabled": true, "error": null,
            "remote": { "id": "\"etag\"", "modifiedTime": iso(120), "appProperties": { "machine": "desk-pc" } },
            "remote_machine": if conflict == Some("newer") { "work-pc" } else { "desk-pc" },
            "remote_modified": iso(120), "recorded_remote_modified": iso(120),
            "remote_is_this_machine": match conflict { Some("mine") => json!(true), Some("newer") => json!(false), _ => Value::Null },
            "local_synced_at": if conflict == Some("exists") || scene == "first" { String::new() } else { iso(10) },
            "local_mtime": now - 600,
            "conflict": match conflict { Some("newer") | Some("mine") => json!("remote-newer"), Some("exists") => json!("remote-exists"), _ => Value::Null },
            "in_sync": conflict.is_none(),
        });
        if let Some(e) = p.get("syncerror") {
            sync["ok"] = json!(false);
            sync["error"] = json!(e);
        }
        if scene == "first" {
            for (k, v) in [
                ("remote", Value::Null),
                ("remote_machine", json!("")),
                ("remote_modified", json!("")),
                ("conflict", Value::Null),
                ("in_sync", json!(false)),
            ] {
                sync[k] = v;
            }
        }
        let app = p.is("app", "1");
        let pairs = if scene == "new" || scene == "first" || app {
            json!([])
        } else {
            let documents = if p.is("error", "1") {
                json!({
                    "key": "Documents|two-way", "name": "Documents", "state": "error", "paused": false, "offline": false,
                    "pair": { "remote": "Documents", "local": "~/Documents", "mode": "two-way", "trigger": "change", "interval": 10, "exclude": [] },
                    "local_effective": "/home/sam/Documents", "running": false, "last_run": now - 300, "last_ok": false,
                    "last_error": "11-01 17:02:11:514 [ warning nextcloud.sync.networkjob.put ]: PUT of \"Documents/thesis.pdf\" FINISHED WITH STATUS \"UnknownContentError Server replied \\\"507 Insufficient Storage\\\" to \\\"PUT https://cloud.example.net/remote.php/dav/files/sam/Documents/thesis.pdf\\\"\"\n11-01 17:02:11:520 [ critical nextcloud.sync.engine ]: Insufficient remote storage\n#=#=#=# Syncing changes.",
                    "conflicts": []
                })
            } else {
                json!({
                    "key": "Documents|two-way", "name": "Documents", "state": if offline { "offline" } else { "synced" }, "paused": false, "offline": offline,
                    "pair": { "remote": "Documents", "local": "~/Documents", "mode": "two-way", "trigger": "change", "interval": 10, "exclude": [] },
                    "local_effective": "/home/sam/Documents", "running": false, "last_run": now - 120, "last_ok": true, "last_error": "", "conflicts": []
                })
            };
            json!([
                documents,
                {
                    "key": "Projects|two-way", "name": "Projects", "state": "conflict", "paused": false, "offline": false,
                    "pair": { "remote": "Projects", "local": "~/Projects", "mode": "two-way", "trigger": "change", "interval": 10, "exclude": ["node_modules", "target"] },
                    "local_effective": "/home/sam/Projects", "running": false, "last_run": now - 540, "last_ok": true, "last_error": "",
                    "conflicts": conflict_files
                },
                {
                    "key": "Photos|upload", "name": "Pictures", "state": "paused", "paused": true, "offline": false,
                    "pair": { "remote": "Photos", "local": "~/Pictures", "mode": "upload", "trigger": "change", "interval": 30, "exclude": [] },
                    "local_effective": "/home/sam/Pictures", "running": false, "last_run": now - 86400, "last_ok": true, "last_error": "", "conflicts": []
                }
            ])
        };
        let folders = json!({
            "pairs": pairs, "auto": true, "syncing": false, "conflicts": n_conflicts,
            "errors": if p.is("error", "1") { 1 } else { 0 },
            "engines": { "nextcloudcmd": true, "rclone": true },
            "app": if app { json!({ "running": true, "folders": [{ "local": "/home/sam/Nextcloud", "remote": "", "paused": false, "name": "Nextcloud" }] }) } else { json!({ "running": false, "folders": [] }) },
            "account_folder": { "path": "/home/sam/Nextcloud", "state": if app { "synced" } else { "mounted" } },
            "takeover": null
        });
        let machines = if p.is("machines", "0") {
            json!([])
        } else {
            json!([
                { "id": "a1b2c3d4e5f60718", "name": "desk-pc", "last_seen": iso(2), "ewe_version": "0.9.23", "apps_count": 24 },
                { "id": "0f1e2d3c4b5a6978", "name": "work-pc", "last_seen": iso(60 * 26), "ewe_version": "0.9.22", "apps_count": 6 }
            ])
        };
        Mock {
            params,
            cloud,
            sync,
            folders,
            machines,
        }
    }

    /// The folder pair with this key in the mock's list.
    fn pair_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.folders["pairs"]
            .as_array_mut()?
            .iter_mut()
            .find(|p| p["key"] == key)
    }

    /// The answer to `cmd`, or None when `slow=<its name>` (it never answers).
    pub fn answer(&mut self, cmd: &Cmd) -> Option<Answer> {
        if self.params.get("slow") == Some(cmd.name()) {
            return None;
        }
        let p = &self.params;
        Some(Ok(match cmd {
            Cmd::CloudStatus => self.cloud.clone(),
            Cmd::CloudAvatar => {
                json!({ "ok": true, "path": format!("data:image/svg+xml;utf8,{AVATAR_SVG}") })
            }
            Cmd::SyncStatus => self.sync.clone(),
            Cmd::BrowserStatus => {
                let ms = jiff::Timestamp::now().as_millisecond();
                if p.is("browser", "error") {
                    json!({ "installed": true, "on": true, "state": "error", "last_sync": ms - 7_200_000, "error": "The account didn’t accept the upload (HTTP 403)." })
                } else {
                    json!({ "installed": true, "on": true, "state": "idle", "last_sync": ms - 240_000, "error": null })
                }
            }
            Cmd::SafeStatus => {
                json!({ "installed": true, "answered": true, "set_up": true, "place": "nextcloud", "state": "in-sync", "last": iso(30) })
            }
            Cmd::FoldersList => self.folders.clone(),
            Cmd::FoldersSet(pairs) => {
                let items: Vec<Value> = pairs
                    .iter()
                    .map(|pr| {
                        let name = pr.local.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
                        json!({
                            "key": pr.key(), "pair": pr, "name": name, "state": "syncing", "paused": false, "offline": false,
                            "local_effective": pr.local.replacen('~', "/home/sam", 1), "running": true,
                            "last_run": 0, "last_ok": false, "last_error": "", "conflicts": []
                        })
                    })
                    .collect();
                self.folders["pairs"] = json!(items);
                self.folders["conflicts"] = json!(0);
                self.folders.clone()
            }
            Cmd::FoldersRun(_) => json!({ "ok": true }),
            Cmd::FoldersSuggest => {
                // what is already connected is not suggested (devmock.js)
                let taken: Vec<String> = self.folders["pairs"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|p| p["pair"]["local"].as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                let items: Vec<Value> = [
                    json!({ "kind": "desktop", "name": "Desktop", "local": "~/Desktop", "remote": "Desktop", "in_account": false, "remote_size": null, "exclude": [] }),
                    json!({ "kind": "documents", "name": "Documents", "local": "~/Documents", "remote": "Documents", "in_account": true, "remote_size": 314572800u64, "exclude": [] }),
                    json!({ "kind": "pictures", "name": "Pictures", "local": "~/Pictures", "remote": "Pictures", "in_account": false, "remote_size": null, "exclude": [] }),
                    json!({ "kind": "music", "name": "Music", "local": "~/Music", "remote": "Music", "in_account": false, "remote_size": null, "exclude": [] }),
                ]
                .into_iter()
                .filter(|s| !taken.iter().any(|t| Some(t.as_str()) == s["local"].as_str()))
                .collect();
                json!({ "items": items })
            }
            Cmd::FolderSize(path) => {
                let bytes: u64 = match path.as_str() {
                    "~/Desktop" => 52428800,
                    "~/Documents" => 1288490188,
                    "~/Pictures" => 4294967296,
                    "~/Music" => 9663676416,
                    _ => 1048576,
                };
                json!({ "bytes": bytes, "files": 812, "more": path == "~/Music" })
            }
            Cmd::MachinesList => self.machines.clone(),
            Cmd::ThisMachine => {
                json!({ "id": "a1b2c3d4e5f60718", "name": "desk-pc", "ewe_version": "0.9.23" })
            }
            Cmd::ConfSet(..) | Cmd::OpenSafe => Value::Null,
            Cmd::Push(_) => {
                json!({ "ok": true, "machine": "desk-pc", "modified": iso(0), "local_synced_at": iso(0) })
            }
            Cmd::SyncEverything => json!({ "ok": true, "action": "none" }),
            Cmd::RestorePreview => json!({
                "exists": true, "machine": "desk-pc", "mine": false, "modified": iso(60 * 5),
                "folders": [
                    { "name": "Documents", "local": "~/Documents", "remote": "Documents", "mode": "two-way", "size": 314572800u64 },
                    { "name": "Projects", "local": "~/Projects", "remote": "Projects", "mode": "two-way", "size": 1825361100u64 }
                ],
                "apps": 24, "browser": true, "safe": true, "scheme": "ewe-dark"
            }),
            Cmd::RestoreEverything => {
                json!({ "ok": true, "apps": 24, "folders": 2, "machine": "desk-pc" })
            }
            Cmd::MailStatus => json!({ "ok": true, "configured": true, "count": 2 }),
            // Folders (phase 2a): devmock.js's handlers
            Cmd::FoldersPause(key, paused) => {
                if let Some(it) = self.pair_mut(key) {
                    it["paused"] = json!(paused);
                    it["state"] = json!(if *paused { "paused" } else { "synced" });
                }
                self.folders.clone()
            }
            Cmd::FoldersResolve(key, ..) => {
                if let Some(it) = self.pair_mut(key) {
                    it["conflicts"] = json!([]);
                }
                self.folders["conflicts"] = json!(0);
                self.folders.clone()
            }
            Cmd::FoldersTakeover => {
                self.folders["app"] = json!({ "running": false, "folders": [] });
                self.folders["pairs"] = json!([{
                    "key": "|two-way", "name": "Nextcloud", "state": "syncing", "paused": false, "offline": false,
                    "pair": { "remote": "", "local": "~/Nextcloud", "mode": "two-way", "trigger": "change", "interval": 10, "exclude": [], "hidden": true },
                    "local_effective": "/home/sam/Nextcloud", "running": true, "last_run": 0, "last_ok": false, "last_error": "", "conflicts": []
                }]);
                self.folders.clone()
            }
            Cmd::FolderOpen(_) => Value::Null,
            Cmd::RemoteList(path) => {
                if path.is_empty() {
                    json!({ "path": "", "size": 1288490188u64, "free": 4080218931u64, "used": 1288490188u64, "items": [
                        { "name": "Documents", "path": "Documents", "dir": true, "size": 314572800u64 },
                        { "name": "ewe", "path": "ewe", "dir": true, "size": 409600 },
                        { "name": "Photos", "path": "Photos", "dir": true, "size": 943718400u64 },
                        { "name": "Readme.md", "path": "Readme.md", "dir": false, "size": 1024 }
                    ]})
                } else {
                    json!({ "path": path, "size": 1288490188u64, "free": null, "used": 1288490188u64, "items": [
                        { "name": "2026", "path": format!("{path}/2026"), "dir": true, "size": 734003200u64 },
                        { "name": "cover.png", "path": format!("{path}/cover.png"), "dir": false, "size": 204800 }
                    ]})
                }
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_reads_like_location_search() {
        let p = Params::parse("?scheme=ewe-dark&pane=Settings%20%26%20apps&still&a+b=c");
        assert_eq!(p.get("pane"), Some("Settings & apps"));
        assert_eq!(p.get("still"), Some(""));
        assert_eq!(p.get("a b"), Some("c"));
    }

    #[test]
    fn slow_never_answers_and_the_rest_do() {
        let mut m = Mock::new(Params::parse("slow=machines_list&error=1"));
        assert!(m.answer(&Cmd::MachinesList).is_none());
        let f = m.answer(&Cmd::FoldersList).unwrap().unwrap();
        assert_eq!(f["pairs"][0]["state"], "error");
        let out = Mock::new(Params::parse("state=out"))
            .answer(&Cmd::CloudStatus)
            .unwrap()
            .unwrap();
        assert_eq!(out["signed_in"], false);
    }

    #[test]
    fn only_example_people_in_the_mock() {
        let m = Mock::new(Params::parse(""));
        let all = format!("{}{}{}{}", m.cloud, m.sync, m.folders, m.machines);
        // every address and server is an example one, every computer a fixture's
        for word in all.split(|c: char| !(c.is_alphanumeric() || "@.-".contains(c))) {
            if word.contains('@') {
                assert!(
                    word.ends_with("@example.net"),
                    "an address that is not an example: {word}"
                );
            }
            if word.contains('.') && word.chars().any(char::is_alphabetic) && word.ends_with(".net")
            {
                assert!(
                    word.ends_with("example.net"),
                    "a server that is not an example: {word}"
                );
            }
        }
        for m in m.machines.as_array().unwrap() {
            assert!(matches!(m["name"].as_str(), Some("desk-pc" | "work-pc")));
        }
    }
}
