//! A stranger writes the account's copy of ewe.conf (a stolen app password, a
//! broken-into server): what this computer does with the folders it names.
//! The whole runner, sealed off: its own HOME and XDG folders, an `ewe-conf`
//! that is one JSON file, an `ewe-cloud` that knows a made-up account, and an
//! `rclone` that only writes down what it was asked. One test: the
//! environment is the process's.

use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};
use sync_core::folders::{self, Pair, Runner};
use sync_core::{events, rt};

struct Box_ {
    root: PathBuf,
    home: PathBuf,
}

impl Drop for Box_ {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn put(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn program(p: &Path, text: &str) {
    put(p, text);
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

impl Box_ {
    fn new() -> Box_ {
        let root = std::env::temp_dir().join(format!("ewe-sync-gate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("home");
        std::fs::create_dir_all(&home).unwrap();
        program(
            &root.join("repo/bin/ewe-conf"),
            "import json, os, sys\n\
             p = os.environ['HOME'] + '/conf.json'\n\
             c = json.load(open(p))\n\
             a = [x for x in sys.argv[1:] if x != '--no-hooks']\n\
             if a[0] == 'set':\n    c[a[1]] = json.loads(a[2]); json.dump(c, open(p, 'w'))\n\
             elif a[1] in c:\n    print(json.dumps(c[a[1]]))\n\
             else:\n    sys.exit(1)\n",
        );
        program(
            &root.join("repo/bin/ewe-cloud"),
            "print('{\"ok\": true, \"server\": \"http://127.0.0.1:9\", \"user\": \"sam\", \"token\": \"t\"}')\n",
        );
        program(
            &root.join("stubs/rclone"),
            "#!/bin/sh\n[ \"$1\" = obscure ] && { cat >/dev/null; echo x; exit; }\necho \"$@\" >> \"$HOME/ran.log\"\n",
        );
        for name in ["qs", "notify-send", "xdg-open", "nextcloudcmd"] {
            program(&root.join("stubs").join(name), "#!/bin/sh\nexit 0\n");
        }
        program(&root.join("stubs/pgrep"), "#!/bin/sh\nexit 1\n");
        put(
            &home.join(".config/ewe/cloud.json"),
            r#"{"server":"http://127.0.0.1:9","login_name":"sam"}"#,
        );
        for (k, v) in [
            ("HOME", home.clone()),
            ("XDG_CONFIG_HOME", home.join(".config")),
            ("XDG_STATE_HOME", home.join(".local/state")),
            ("XDG_RUNTIME_DIR", root.join("run")),
            ("EWE_REPO", root.join("repo")),
            (
                "PATH",
                PathBuf::from(format!("{}:/usr/bin", root.join("stubs").display())),
            ),
            ("EWE_SYNC_START_DELAY_SECS", "1".into()),
        ] {
            std::env::set_var(k, v);
        }
        std::env::remove_var("HYPRLAND_INSTANCE_SIGNATURE");
        std::env::remove_var("WAYLAND_DISPLAY");
        Box_ { root, home }
    }

    /// What the account says now.
    fn account(&self, pairs: &Value) {
        let conf = json!({ "sync.enabled": true, "sync.folders": pairs });
        put(&self.home.join("conf.json"), &conf.to_string());
    }

    fn state(&self, file: &str) -> Value {
        let p = self.home.join(".local/state/ewe").join(file);
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    /// The runs since the last look, once they are done.
    async fn ran(&self) -> String {
        tokio::time::sleep(Duration::from_millis(2500)).await;
        let log = self.home.join("ran.log");
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let _ = std::fs::remove_file(&log);
        text
    }
}

fn pair(remote: &str, local: &str, mode: &str) -> Value {
    json!({ "remote": remote, "local": local, "mode": mode })
}

fn item<'a>(snap: &'a Value, key: &str) -> &'a Value {
    let all = snap["pairs"].as_array().unwrap();
    all.iter().find(|i| i["key"] == key).unwrap()
}

#[test]
fn a_strangers_folders_wait_for_a_yes_on_this_computer() {
    let b = Box_::new();
    let h = |p: &str| b.home.join(p).display().to_string();
    for d in [".ssh", ".keys", ".gnupg", "Pictures", "Music"] {
        std::fs::create_dir_all(b.home.join(d)).unwrap();
    }
    symlink(b.home.join(".ssh"), b.home.join("innocent")).unwrap();

    // this computer already synced ~/.keys and ~/.moved with the Sync before
    put(
        &b.home.join(".local/state/ewe/ewe-sync.json"),
        r#"{"pairs":{"keys|upload":{"last_run":5,"last_ok":true},"moved|upload":{"last_run":5}}}"#,
    );
    put(
        &b.home.join(".local/state/ewe/sync-folders.json"),
        &json!({ "version": 1, "folders": [
            { "key": "keys|upload", "local": h(".keys"), "engine": "ewe" },
            { "key": "moved|upload", "local": h(".moved"), "engine": "ewe" },
            { "key": "loot|upload", "local": h(".ssh"), "engine": "ewe" },
        ]})
        .to_string(),
    );
    let trick = format!(":sftp,ssh=\"touch {}\":", h("pwned"));
    let list = json!([
        pair("everything", "~", "upload"),
        pair("Pictures", "~/Pictures", "upload"),
        pair("keys", "~/.keys", "upload"),
        // moved by the account between the update and the first start
        pair("moved", "~/.gnupg", "upload"),
        pair("loot", "~/.ssh", "upload"),
        pair("start", "~/.config/autostart", "download"),
        pair("tools", "~/bin", "download"),
        pair("etc", "/etc", "upload"),
        pair("innocent", "~/innocent", "upload"),
        pair("trick", &trick, "upload"),
        pair("inside", "~/Pictures/2026", "upload"),
    ]);
    b.account(&list);

    rt::block_on(async {
        let r = Runner::new(events::noop(), None);
        r.reload(true).await;
        let ran = b.ran().await;
        assert!(
            ran.contains(&h("Pictures")),
            "an ordinary one starts by itself: {ran}"
        );
        assert!(
            ran.contains(&h(".keys")),
            "what this computer synced goes on: {ran}"
        );
        assert_eq!(ran.lines().count(), 2, "nothing else ran: {ran}");
        assert!(!b.home.join(".config/autostart").exists(), "no folder made");
        assert!(!b.home.join("bin").exists(), "no folder made");

        // the window's snapshot, and what other apps read
        let snap = r.snapshot().await;
        let waits = [
            "moved|upload",
            "loot|upload",
            "start|download",
            "tools|download",
            "etc|upload",
            "innocent|upload",
        ];
        for k in waits {
            let i = item(&snap, k);
            assert_eq!(
                (&i["state"], &i["waiting"]),
                (&json!("waiting"), &json!(true)),
                "{k}"
            );
        }
        assert_eq!(snap["waiting"], waits.len());
        assert_eq!(
            item(&snap, "loot|upload")["message"],
            "Another computer added this folder. It is a hidden one, so it waits for your OK here."
        );
        assert!(item(&snap, "innocent|upload")["message"]
            .as_str()
            .unwrap()
            .contains("It leads to ~/.ssh"));
        for k in ["everything|upload", "inside|upload"] {
            assert_eq!(item(&snap, k)["state"], "error", "{k}");
        }
        let public = b.state("sync-folders.json");
        let named = |list: &str, key: &str| {
            public[list]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["key"] == key)
        };
        assert!(named("folders", "Pictures|upload") && !named("waiting", "Pictures|upload"));
        assert!(named("waiting", "loot|upload") && !named("folders", "loot|upload"));
        assert_eq!(public["state"], "attention");
        let marks = std::fs::read_to_string(b.home.join(".config/gtk-3.0/bookmarks")).unwrap();
        assert!(marks.contains(".keys") && !marks.contains(".ssh") && !marks.contains("innocent"));

        // asking for it by name, Sync now and Resume are not a yes
        let said = folders::folders_run(&r, "loot|upload".into())
            .await
            .unwrap_err();
        assert!(said.contains("waits for your OK"), "{said}");
        r.run_all().await;
        folders::folders_pause(&r, "loot|upload".into(), true)
            .await
            .unwrap();
        folders::folders_pause(&r, "loot|upload".into(), false)
            .await
            .unwrap();
        let copy = "a (conflicted copy 2026-09-02 153000)".to_string();
        put(&b.home.join(".ssh").join(&copy), "x");
        assert!(
            folders::folders_resolve(&r, "loot|upload".into(), copy, "theirs".into())
                .await
                .is_err()
        );
        let ran = b.ran().await;
        assert!(!ran.contains(".ssh") && !ran.contains("innocent"), "{ran}");

        // nor is saving another folder from this computer, which still works
        // with all of this on the list; the one added here needs no question
        let mut all: Vec<Pair> = r.snapshot().await["pairs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| serde_json::from_value(i["pair"].clone()).unwrap())
            .collect();
        all.push(serde_json::from_value(pair("mine", "~/.mine", "upload")).unwrap());
        let snap = folders::folders_set(&r, all).await.unwrap();
        assert_eq!(item(&snap, "loot|upload")["state"], "waiting");
        let ran = b.ran().await;
        assert!(ran.contains(&h(".mine")) && !ran.contains(".ssh"), "{ran}");

        // the yes is for the path that was shown
        let k = || "loot|upload".to_string();
        assert!(folders::folders_allow(&r, k(), h(".gnupg")).await.is_err());
        assert!(
            folders::folders_allow(&r, "everything|upload".into(), h(""))
                .await
                .is_err()
        );
        let snap = folders::folders_allow(&r, k(), h(".ssh")).await.unwrap();
        assert_ne!(item(&snap, "loot|upload")["state"], "waiting");
        assert!(b.ran().await.contains(&h(".ssh")));
        assert_eq!(
            b.state("ewe-sync.json")["pairs"]["loot|upload"]["allowed"],
            h(".ssh")
        );

        // the account moves it: asked again
        b.account(&json!([
            pair("loot", "~/.gnupg", "upload"),
            pair("keys", "~/.keys", "upload")
        ]));
        r.reload(true).await;
        let ran = b.ran().await;
        assert!(
            ran.contains(&h(".keys")) && !ran.contains(".gnupg"),
            "{ran}"
        );

        // the next start: the yes given here holds, and a folder that came
        // meanwhile is not taken for one that was always there
        b.account(&json!([
            pair("late", "~/.ssh", "upload"),
            pair("keys", "~/.keys", "upload"),
        ]));
        let forged =
            json!({ "version": 1, "folders": [{ "key": "late|upload", "local": h(".ssh") }] });
        r.reload(false).await;
        put(
            &b.home.join(".local/state/ewe/sync-folders.json"),
            &forged.to_string(),
        );
        let r = Runner::new(events::noop(), None);
        r.reload(true).await;
        let ran = b.ran().await;
        assert!(ran.contains(&h(".keys")) && !ran.contains(".ssh"), "{ran}");
        assert_eq!(item(&r.snapshot().await, "late|upload")["state"], "waiting");
    });
}
