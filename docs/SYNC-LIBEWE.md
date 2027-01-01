# ewe Sync on libewe — the port (2026-12-06)

Owner, 2026-12-06: "start doing same for sync and komble. same libewe builds".

ewe Sync (`ewe-sync`) leaves Tauri + WebKitGTK + Svelte and becomes a native Rust app on
**libewe** (ewe's iced 0.14 toolkit, `github.com/prj786/libewe`, RFC-014), the way ewe Files
did in ewe-apps 0.8.0 (`ewe-apps/docs/FILES-LIBEWE.md` — read its gotchas first). The Rust
back end stays; the page (`src/*.svelte`, `app.css`, `components.css`, `tokens.css`) becomes
`view` + `update`.

## The three rules of this port

1. **The design does not change.** The 0.18.0-beta page is the spec: same layout, sizes,
   spacing, token colours, words (copied verbatim), icons, states, keys and behaviour. Every
   part is built from libewe components and tokens (workspace rule 8: no raw colour, size or
   duration). Reference shots of 0.18 (dark + light, every pane and state below) are compared
   side by side with the new app's before a part is called done.
2. **Faster and sturdier, measured.** No web view, no IPC. Nothing blocks the UI thread: every
   back-end call is a `Task` on the back end's own runtime; the folder runner's events stream in
   through a `Subscription`. Start-up to painted and PSS are measured against the installed
   Tauri build (`/usr/bin/ewe-sync`) back to back, with the window and resident with none.
3. **Same contracts.** Everything in "The contracts" below keeps its name, shape and
   behaviour. Nothing in ewe, the shell or other apps changes.

## The contracts (inventory, 0.18.0-beta)

**Process and window**

| what | contract | who depends on it |
| --- | --- | --- |
| binary | `/usr/bin/ewe-sync` | everyone below |
| app id / `StartupWMClass` | `ewe-sync` (the desktop file and icon are `io.github.prj786.ewe-sync`) | shell `Globals.qml` `focusWindowByClass("ewe-sync")`, `ewe-game` (a client class starting `ewe-sync`), the dock |
| desktop entry | `packaging/io.github.prj786.ewe-sync.desktop`, `Exec=ewe-sync` | launcher, Komble |
| autostart | user unit `ewe-sync.service`: `ExecStart=/usr/bin/ewe-sync --hidden`, `ExecCondition` on the Wayland socket, `Restart=on-failure` | `ewe-setup` / `autostart.sh` enable + start it; `ewe-game` stops and starts it; `power.sh` stops it at logout |
| `--hidden` | no window; the bar feed and the folder runner run for the session; ignored when `--pane`/`--add-folder` is given | the unit |
| window | built on demand, 960 × 640, undecorated, no minimum size, title "ewe Sync"; **closing it destroys it and the process stays** (Tauri: the WebKit process is terminated with it and the heap trimmed 3 s later) | — |
| single instance | a second launch hands its argv to the running one and exits; the running one shows the window (always, even for a second `--hidden`), on the asked pane | everyone who runs `ewe-sync …` |
| `--pane <id>` / `--pane=<id>` | ids `overview folders machine machines account mail google` (public: never renamed with the labels; the page also took `computers`, `settings`) | ewe Files (`misc.rs`), ewe Settings, ewe Web (`account.manage`: `--pane overview`), the shell |
| `--add-folder <path>` | absolute, no `..`; opens Folders with the add sheet filled | ewe Files' "Keep in your account…" |
| `--status` | prints `sync-folders.json` (or a signed-in/out stand-in) as one JSON line, exit 0 | support |
| `--check` | `{ok, tools, cloud, sync, machines, this_machine}`, exit 0 when every tool is found, else 1 (as 0.18 does) | `tests/smoke.sh`, support |
| `--version` | **new**: libewe prints `{"ok":true,"name","product","version","toolkit"}` (0.18 had none and started the app) | rule 5 |
| panic | one line in the journal, identifier = the binary (libewe's `desktop::init` does what `crash.rs` did) | `journalctl -t ewe-sync -p crit` |
| keys | Ctrl+1 … Ctrl+7 open the panes in rail order; Up/Down move in the rail | — |

**The bar, the shell, notifications**

| what | contract |
| --- | --- |
| the bar's glyph | `qs ipc call sync state <signed-out\|offline\|syncing\|conflict\|idle> "ewe Sync — <name>"` (or `… — not signed in`) on every change and once per 2-minute poll — `IpcHub.qml`, public API (`sync_core::bar`) |
| shell pokes | `qs ipc call cloud refresh\|syncSoon\|applyRestore` (an allowlist) after sign-in/out, conf writes, restores |
| conflicts | `notify-send -a "ewe Sync" -i folder-sync -A open="Choose which to keep" "<folder>: N files changed in two places" "Both copies are kept. Open ewe Sync to choose which one stays."`; "open" shows the window on Folders (`show` event) |
| Sync now, everyone | `~/.local/state/ewe/sync-now` (epoch ms, atomic) — the signal for apps that sync by themselves; nothing reads it since ewe Browser was retired (0.19.2), ewe Web has no sync yet; `ewe-safe sync` for Safe |

**Files on disk** (`~/.local/state/ewe/` is this computer's and never syncs)

| file | r/w | contract |
| --- | --- | --- |
| `~/.local/state/ewe/sync-folders.json` | w | **public**: `{version: 1, updated_at, signed_in, account, auto, state, folders[{key,name,local,remote,mode,engine,state,last_sync,conflicts,error}], waiting[{key,name,local,remote,mode,state,message}], account_folder}` — `waiting` = folders another computer added that need a yes here, not synced and so not in `folders` — ewe Files (`places.rs`), `ewe-files`, `ewe-portal` |
| `~/.local/state/ewe/ewe-sync.json` | rw | per-machine pair state (local override, pause, last run, conflicts, ETag, `allowed` = the path this computer said yes to), `asks` (written by a Sync that asks; without it what already ran is kept once), owned bookmarks, takeover record |
| `~/.local/state/ewe/ewe-sync.lock` | rw | **new**: the folder runner's exclusive lock (one runner per user; see "What is new") |
| `~/.local/state/ewe/ewe-sync-home/` | w | nextcloudcmd's private HOME: `.netrc` (0600, the app password never on argv), `exclude-*.lst`, `links-*.lst` (linked folders a download goes around) |
| `~/.local/state/ewe/nextcloud-app/` | w | the Nextcloud app's autostart entry after a takeover (kept, not deleted) |
| `~/.local/state/ewe/restore-preview-<pid>.conf` | rw | the account's ewe.conf for the restore preview, removed after reading |
| `~/.config/ewe/ewe.conf` | via `ewe-conf` only | keys `sync.enabled`, `sync.folders` (`[[sync.folders]]`), after sign-in `sync.provider/server/user/folder` — rule 1 (`sync.browser`, ewe Browser's switch, is neither read nor set since 0.19.2; a value already there stays) |
| `~/.config/ewe/cloud.json` | r | the account's non-secret facts (ewe-cloud writes it) |
| `~/.config/ewe/oauth-client.json` | r | the person's own Google client (exists / parses) |
| `~/.config/gtk-3.0/bookmarks` | rw | a bookmark per connected folder that is not a user folder; only ewe-sync's own are ever removed |
| `~/.config/Nextcloud/nextcloud.cfg`, autostart entries | r (moved on takeover) | the Nextcloud app's folders |
| app state | rw | **changes**: WebKit's localStorage (`ewe-sync.restoreDismissed`, `ewe-sync.startDismissed`) becomes `$XDG_STATE_HOME/<app id>/overview.json`, (`ewe-sync.lastServer`, `ewe-sync.lastUser`) `account.json` — an address and a name, never a password; the window's size `window.json` (libewe) |

**The account and the keyring**

- The app password lives in the keyring only (`ewe-cloud`, service `ewe-cloud`); mail passwords
  through `ewe-mail`. Passwords go to the tools on **stdin**, never argv. Nothing secret in
  ewe.conf (rule 2).
- WebDAV next to ewe.conf: `ewe/machines/<id>.json` (id = first 16 hex of
  sha256("ewe:" + /etc/machine-id), shared with ewe-remote; a legacy `<hostname>.json` of this
  computer is deleted), MKCOL / PROPFIND / ETag polls of the pairs' folders every 45 s
  (`EWE_SYNC_POLL_SECS`), a catch-up run 15 s after start (`EWE_SYNC_START_DELAY_SECS`).
- The tools, run as argv (`python3 <tool>`, found in `$EWE_REPO/bin`, `~/.local/share/ewe/bin`,
  `~/.config/quickshell/../../bin`, `/usr/bin`): `ewe-cloud` (status, login, logout, avatar,
  token), `ewe-conf` (sync-status, push, pull, apply, sync, get, set --no-hooks), `ewe-auth`
  (keyring-reset, status, login, logout), `ewe-mail` (status, login, logout, accounts,
  autoconfig, set, unseen), `ewe-plugin restore --bundled`, `ewe-files setup|unmount|forget`;
  the engines `nextcloudcmd` and `rclone`; `nextcloud --quit`; `~/.config/hypr/scripts/power.sh
  logout`; `ewe-safe status|sync`, `ewe-safe-app`, `xdg-open <path>` (a connected folder;
  `ewe-browser open` before 0.19.2).
- Environment: `EWE_REPO`, `EWE_FILES_MOUNT`, `EWE_SYNC_POLL_SECS`, `EWE_SYNC_START_DELAY_SECS`.

## Layout

```
Cargo.toml           one cargo workspace (resolver 2), one Cargo.lock, one target/; the release
                     profile; [patch.crates-io] iced_tiny_skia = libewe's at the pinned rev
crates/sync-core     ewe-sync-core (lib sync_core): the back end, no UI toolkit — tools, cloud,
                     folders (the runner), remote (WebDAV), ncapp, overview, accounts, bar (the
                     bar's state machine), events (`Emit`), rt (its own tokio runtime), and
                     `Service` (bar + runner, the resident half)
app                  the app: package, binary and App::ID `ewe-sync` (since the switch, 0.19;
                     `ewe-sync-next` before); libewe from git, pinned by rev (both lines of
                     app/Cargo.toml)
packaging/           the desktop entry, the user unit, the SVG and its PNGs (icons/hicolor),
                     the font licences (licenses/: Geist, Lucide — libewe embeds both)
scripts/shot.sh      a sealed-off headless shot of either build (below)
scripts/perf.sh      start-up to painted + PSS of either build, back to back
```

### The app's module map (`app/src`)

```
main.rs              trace mark, --check / --status (before any window code), tiny-skia unless
                     ICED_BACKEND says otherwise, ewe::app::run
lib.rs               the modules; English only (the page had no other language): no Fluent
                     catalogue until ewe Sync gets a second language
app.rs               SyncApp (the App): Pane, Message, Ask (what an answer answers), update,
                     subscription, activate, window_opened/closed, start_hidden, the --shot=
                     scenes (`scene()`), SyncApp::demo (tests, previews); `go` (every change
                     of pane) and `leave` (what a pane left lets go of, phase 3); `passive()`
model.rs             the back end's answers as types (Cloud, Folders, Safe, Machine…)
                     and stores.js in Rust: attention (Need), nav_counts, status_line,
                     folder_error, settings_error, fmt_bytes, fmt_time, Overview's row words
style.rs             the page's own rules libewe draws otherwise (group header in its own
                     letters, the rows' extra 2px, the secondary trail, the note) and the
                     narrow tier (`narrow`, `page`, `row`; `accent_outline`, phase 2d)
services/backend.rs  Cmd (one per page command) → Live (sync-core on its runtime) or Mock;
                     `Backend::passive`; `Secret` and `forget` (a password zeroed when it goes)
services/mock.rs     devmock.js in Rust (the same query parameters), scrubbed of real data
services/events.rs   the back end's Emit → one channel → Message::Event (the receiver goes
                     back to the bus when its stream ends)
services/launch.rs   the flags (the old parse_deep_link + the shot flags)
services/avatar.rs   the account's picture: data: URL → pixels on a worker (PNG/JPEG/GIF/WebP/SVG)
services/guard.rs    until the switch: does another ewe-sync keep this state folder's folders
                     (not a one-shot --status/--check/--version, not another home's)?
services/trim.rs     malloc_trim 3 s after the window closes
view/mod.rs          the window's layers: toaster(modal(with_sheet(app_shell(rail, pane), the
                     pane's sheet), the pane's dialog)); --shot-width/height root
view/rail.rs         side_nav with toned counts + the footer (who, state line) + the version
view/overview.rs     Overview, every state
view/machines.rs     Computers
folders.rs           Folders (2a): state, folders::Msg / Ask / Shot, update, answers, `shown`,
                     `leave`, the --add-folder sheet, the words
view/folders.rs      the Folders page, its ⋯ menus (menu_at, end-aligned), questions, sheet
view/folder_form.rs  the add / change sheet and the account picker step
view/layout.rs       auto_grid (`.suggest`'s CSS grid)
mail.rs, google.rs   Mail and Google (2c): state, Msg / Ask / Shot, update, answers
view/mail.rs         Mail, the add/change sheet, the remove dialog
view/google.rs       Google
view/accounts.rs     what Mail and Google draw alike (a group with a header action, `line` —
                     a row with any element as description —, kv, step_dot, info_note)
machine.rs           Settings & apps (2b): state, machine::Msg / Ask / Step, update, answers
account.rs           Account (2b): state (the form; the password only until it is sent),
                     account::Msg / Ask / Step, the sign-in and sign-out, account.json
view/machine.rs      Settings & apps, every state, the restore dialog; the parts both 2b
                     panes draw the page's way (well with the page's own dividers, kv_row,
                     alert with a body and wrapping actions, the ghost danger button)
view/account.rs      Account, every state, the sign-out dialog
tests/ui.rs          the window under ewe::test
tests/narrow.rs      the < 480px tier (phase 2d)
tests/account.rs     Settings & apps and Account under ewe::test
tests/folders.rs     Folders (2a); tests/mail.rs Mail and Google (2c)
tests/panes.rs       across panes (phase 3): what a pane left lets go of, Esc's order, the
                     deep links, a second launch hidden, the window closed and opened, a
                     window that only reads, Start syncing before the list is read
```

## What is new underneath

- **Resident with no window.** libewe's runtime always opened its main window and quit after
  the last one closed. New in libewe (`feat/sync-port`, see "libewe changes"):
  `App::start_hidden(&Args)` starts with no window (`--hidden`); `Settings::exit_on_close =
  false` keeps the process after the last window closes and forgets the main window then;
  `Core::open_main_window()` opens it again (or raises it) as the main window; a second launch
  (`Activate`) does that by itself before `App::activate`. The resident part is
  `sync_core::Service` (the bar feed + the folder runner) on the back end's own tokio runtime,
  so it never waits for a window. Closing the window frees its surface and trims the heap.
- **The back end's own runtime** (`sync_core::rt`): every spawn of the runner, the bar and the
  commands lands there, whoever calls (Tauri's runtime, iced's executor, a notification's
  thread); the app runs a command as `Task::perform(rt::run(fut), …)`. `Service::new` reads
  the state file, so it is built in a task too (`Message::Started`), never in `init`.
- **One folder runner per user.** `Service::start` takes an exclusive lock on
  `~/.local/state/ewe/ewe-sync.lock` (held until the process ends) and starts nothing when
  another process holds it, and stays **passive** (`Service::stay_passive`, phase 3): the
  runner reads the list and the keeping process's state file, installs no triggers, runs and
  writes nothing (every change refuses with `folders::PASSIVE`, the window's actions are off),
  and the bar is muted. ewe Sync also looks for a running `ewe-sync` of another build that
  keeps the same state folder (`services/guard.rs`: 0.18 takes no lock, and after `pacman -Syu`
  its resident process runs on until the session ends; a one-shot `--status`/`--check`/
  `--version` does not count, nor a process of this same file) and then stays passive too,
  saying to log out to finish the update.
- **Events** (`sync_core::events`): what the Tauri app emitted (`folders-status`, `login-url`,
  `google-consent-url`) and the conflict notification's "open" (`show`) go through an `Emit`
  callback; the Tauri app turns them into page events, the libewe app into messages.

## Phases

| phase | what | who |
| --- | --- | --- |
| 0 | this plan, the contract inventory, reference shots of 0.18 (every pane and state, both themes), worktree `.wt/sync-libewe` (`feat/sync-libewe`) | agent (2026-12-06) |
| 1 | foundation: sync-core split (the Tauri app on top of it), the libewe app = window + rail + Overview (every state) + Computers, resident/hidden runtime, single instance, flags, `--version`, `--shot=` scenes, tests, shot + perf harness, libewe changes | agent (2026-12-06) |
| 2a | **Folders**: the list (state badges, ⋯ menu: open, sync now, pause, change, stop syncing), conflicts under their folder (keep mine / theirs, all files), errors with Details, the Nextcloud-app takeover alert + dialog, suggested folders, the whole account, the add/change sheet (FolderForm: local picker via `ewe::dialog`, account picker = RemotePicker, Keep in step segmented, more options: when, every N min, exclude, hidden files, engine alerts), `--add-folder` | agent, branch off phase 1 |
| 2b | **Settings & apps** (ThisMachine: backup state, the two-computers decision, Back up / Sync now / Restore + dialog, auto-sync) and **Account** (sign-in: server, user + password, the browser flow with `login-url` Open/Copy, providers, keyring alerts + Reset / Log out, revoked, account facts + storage, Sign out + dialog, `after_sign_in`/`after_sign_out`) | agent, in parallel |
| 2c | **Mail** (accounts + ⋯ menu, add/change sheet with autoconfig and servers, unread check, remove dialog) and **Google** (client file: path, copy, missing/invalid alert; connect flow with `google-consent-url`, Gmail permission, Drive state) | agent, in parallel |
| 2d | **narrow + libewe polish**: the < 480px tier (rows wrap their trail under the text, the page's side padding 16px, alert actions wrap), the libewe gaps below (borders in layout, overline case, rich text in `has_text`), tooltips (the browser alert's first line) | agent, in parallel (libewe parts on `feat/sync-port`) |
| 3 | merge, parity shots of every scene in both themes against `ref/`, read-only review, perf + memory back to back with 0.18 (window and `--hidden`), PKGBUILD (cargo build, depends without webkit2gtk-4.1/gtk3/libayatana-appindicator/nodejs/npm), CI, vault | lead |
| 4 | the switch: `src/`, `src-tauri`, npm files removed; the app becomes package/binary `ewe-sync`, App::ID `ewe-sync`; libewe `feat/sync-port` merged to libewe main and pinned; release — only when the owner says | lead |

How to add a pane's piece (phase 2): a `Cmd` in `services/backend.rs` (and its mock answer in
`services/mock.rs`, devmock.js's), an `Ask` + its arm in `SyncApp::answered`, the state in
`SyncApp`, the view in `view/<pane>.rs`, words verbatim from the `.svelte` file, a scene in
`app::scene()` matching the reference recipe, a test in `tests/ui.rs`. Dialogs: libewe
`dialog()` / `alert_dialog()` in `modal(..)` around the shell in `view/mod.rs` (a pane's
dialog function returns `None` unless its pane is up); sheets: `with_sheet(..)`; menus:
`menu_button(..).placement(Placement::BelowEnd)` for a row's ⋯. What the pane holds for the
moment (a sheet, a dialog, a menu, a typed password) is dropped in `SyncApp::leave` when
another pane comes up or the window closes — 0.18 unmounted the pane; never change
`app.pane` directly, call `go(pane)` (it runs `leave` and the pane's read on entry). The narrow tier (phase 2d): build the pane's page
with `style::page(w)` and its settings rows with `style::row(title, w)` (it wraps title and
description and, below 480px, drops a wide trailing part under the text), where `w` is the
width `view::window` already computes (`view::width`: the window's, or `--shot-width`) —
pass it in the pane's arm, as `machines::view(app, w)` does. Alerts wrap their actions by
themselves; cards in the pane say `card().in_pane(true)` (`surface-overlay`, the page's
`.ewe-appwin__pane .ewe-card`). Every pane does since phase 3.

## Shots

### Reference shots of 0.18 (phase 0)

The installed Tauri app has no shot scenes and no dev mock inside Tauri, so the references are
the 0.18 page itself against its dev mock (`src/lib/devmock.js`, `?mock=1`), drawn by
WebKitGTK 2.54 — the engine the Tauri app runs — in a headless cage, one ephemeral WebView per
scene, nothing else running (no tool, no network):

```sh
ln -s <a checkout with node_modules>/node_modules node_modules   # or npm ci
npx vite build                                      # → dist/
F=<scratch>/sync-port                               # theme files, webref/, ref/
for v in dark light; do
  ../ewe/bin/ewe-theme build --conf /nonexistent --scheme ewe-$v --json $F/theme-$v/quickshell/theme-tokens.json --css /dev/null
  printf '[desktop.theme]\nscheme = "ewe-%s"\n' $v > $F/ewe-$v.conf
  ../ewe/bin/ewe-theme show --conf $F/ewe-$v.conf > $F/theme-ewe-$v.json     # the page's tokens
done
# dist/ copied to $F/webref, theme-ewe-*.json into $F/webref/.dev-mock/, and the mock scrubbed
# (the owner's address, server, host name and name replaced: sam@example.net,
# cloud.example.net, desk-pc, Sam) — tools/webshot.{sh,py} in the scratchpad, then
webshot.sh $F/ref scenes.tsv          # name <TAB> devmock query <TAB> width <TAB> height
```

The scenes (`ref/<scene>-<dark|light>.png`, 1280 × 720 unless named narrow) and the devmock
query that reaches each: `overview` (default: Projects has a conflict), `overview-out`
(`state=out`), `overview-needs` (`error=1&conflicts=3&conflict=newer&browser=error`),
`overview-offline` (`offline=1`), `overview-new` (`scene=new`: Welcome back),
`overview-first` (`scene=first`: Keep your files), `overview-syncing`
(`slow=sync_everything&click=.ewe-headerbar__actions .ewe-btn`), `overview-toast` (`click=.ewe-row
.ewe-switch`), `folders`, `folders-error`, `folders-app` (`app=1`), `folders-empty`, `folders-out`,
`folders-menu` (the Projects ⋯), `folders-add` (the add sheet), `folders-stop`, `machine`,
`machine-newer`, `machine-exists`, `machine-error` (`syncerror=Host not found`), `machines`,
`machines-empty` (`machines=0`), `machines-out`, `machines-loading` (`slow=machines_list`),
`account`, `account-out` (the sign-in form), `account-keyring` (`keyring=locked`),
`account-signout` (the dialog), `mail`, `mail-empty` (`mail=out`), `mail-add` (the sheet),
`mail-menu`, `google`, `google-out`, and `narrow600-{overview,folders,machines}`,
`narrow420-overview`. (Known: the devmock page shows no version line in the rail — Tauri's
`getVersion()` is not there — and `folders-stop`'s second click missed: the menu shows, not
the dialog.)

### The libewe app's shots

`scripts/shot.sh <binary> <theme-dir> <out.png> [args]` launches either build in cage, sealed
off: a throwaway HOME and XDG dirs, a private runtime dir and session bus, stubs first on PATH
for `qs`, `notify-send`, `nextcloudcmd`, `rclone`, `secret-tool`, `xdg-open`, `ewe-browser`,
`ewe-safe` (they log to `$SHOT_HOME/stub.log`), `EWE_REPO` at an empty tool folder. The app's
`--shot=<scene>` uses the mock (the devmock's answers, same names and parameters) and never
starts the real back end; `--mock=<devmock query>` does the same for any state;
`--shot-width=` / `--shot-height=` lay the root out at that size (cage's output is 1280 × 720).

```sh
cargo build --release -p ewe-sync
for v in dark light; do for scene in overview overview-out overview-needs overview-offline overview-new \
    overview-first overview-syncing overview-toast machines machines-empty machines-out machines-loading; do
  SHOT_WAIT=2.5 scripts/shot.sh target/release/ewe-sync $F/theme-$v $F/new/$scene-$v.png --shot=$scene
done; done
scripts/shot.sh target/release/ewe-sync $F/theme-dark $F/new/narrow600-overview-dark.png --shot=overview --shot-width=600
```

Narrow scenes are the same scenes at `--shot-width=420` (the < 480px tier) or `600` (the
compact rail only). Phase 2d added 0.18 references for them beside the phase-0 ones, same
recipe and scrubbed mock (`webshot.sh`, 420 × 720 unless named 600): `narrow420-{machines,
machines-out,machines-empty,overview-needs,overview-new,overview-first,overview-out}`,
`narrow600-overview-needs` (the scratchpad's `sync-port/p2-narrow/ref/`).

Scenes phase 1 answers: `overview`, `overview-out`, `overview-needs`, `overview-offline`,
`overview-new`, `overview-first`, `overview-syncing` (Sync now pressed, the answer never comes),
`overview-toast` (the first switch turned off: its toast), `machines`, `machines-empty`,
`machines-out`, `machines-loading`; the phase-2 panes answer `folders`, `machine`, `account`,
`mail`, `google` with their headers only.

## Measured (phase 3, 2026-12-06 — release, headless cage, dev box, merged branch)

`scripts/perf.sh`, 7 runs per line, each in a fresh sealed-off home (signed out; `scripts/
stubs.sh` stands in for qs, the engines and ewe-cloud/auth/mail, ewe-conf from /usr/bin reads
the empty home), the installed `/usr/bin/ewe-sync` 0.18.0beta-1 and the libewe release build
(`ewe-sync-next` at 07ab2b4, libewe `feat/sync-port` 6851dec) back to back, old then new per line
(`scratchpad/sync-port/p3/tools/perf-all.sh`). Load average 1.2–1.9 for the window series,
2.3–4.6 for the PSS-only ones. "Painted" = the first screen grab equal to the last one; PSS =
the app and every process it started (WebKit's for 0.18), read 4 s after the launch (`--hidden`:
6 s; the tour: 3 s after it).

|                                                                    | 0.18 (Tauri + WebKit) | libewe (tiny-skia)  |
| ------------------------------------------------------------------ | --------------------- | ------------------- |
| start-up to painted, the window (median of 7, two series)          | 481 ms / 492 ms       | **131 ms / 133 ms** |
| PSS with the window (0.18: app 147 + WebProcess 160 + Network 19)  | 317 MB                | **21–22 MB**        |
| PSS resident, `--hidden`, no window                                | 28 MB                 | **9 MB**            |
| PSS after visiting every pane (Ctrl+1 … Ctrl+7, then Overview)     | 328 MB                | **23 MB**           |
| binary                                                             | 8.4 MB + WebKit, GTK  | **18.1 MB**         |

The libewe binary links libc, libm and libgcc_s only; at run time it opens libwayland-client and
libxkbcommon (and libX11/libxcb: winit's X11 probing) — the package's `depends` ("Phase 4").

Raw runs: the scratchpad's `sync-port/p3/perf/*.log`. 0.18's PSS is higher than phase 1's
209 MB for the same binary (its own process alone is 147 MB here); phase 1 let the real
ewe-cloud/auth/mail read the empty home where this run stubs them, and the cause was not looked
into. The libewe numbers match phase 1's (20 MB, 8 MB).

### Measured (phase 1, 2026-12-06 — release, headless cage, dev box)

`scripts/perf.sh` for both builds, back to back, each run in a fresh sealed-off home (signed
out, the real back end: the tools from /usr/bin read an empty home). "Painted" = the first
screen grab equal to the last one (grim polling); PSS = the app and every helper it started.

|                                                           | 0.18 (Tauri + WebKit, `/usr/bin/ewe-sync`) | libewe (tiny-skia, `ewe-sync-next`) |
| --------------------------------------------------------- | ------------------------------------------ | ----------------------------------- |
| start-up to painted, window (median of 7, two series)     | 552 ms / 471 ms                            | **133 ms / 135 ms**                 |
| PSS with the window (app + WebKitWebProcess + Network)    | 209–210 MB (shot.sh: 216–218 MB)           | **20 MB** (shot.sh: 23 MB)          |
| PSS resident, `--hidden`, no window (median of 5, at 6 s) | 20 MB                                      | **8 MB**                            |
| the mock Overview, signed in, every row and the avatar    | —                                          | 134 ms, 23 MB                       |
| binary                                                    | 8.4 MB + WebKitGTK + GTK                   | 17.1 MB, links 5 libraries, no GTK  |

Raw runs: the scratchpad's `sync-port/perf/*.log`. The first mock run painted at 647 ms: the
mock's SVG avatar was rasterised with `load_system_fonts()` (every system font scanned on the
worker, ~500 ms); `services/avatar.rs` now loads libewe's embedded faces only.

## libewe changes (branch `feat/sync-port` off libewe main `60830c3`, worktree `.wt/libewe-sync`, commit `6102170`, local; phase 2d: `feat/sync-port-polish` on top of it)

The app builds against it through a local, uncommitted `.cargo/config.toml`
(`[patch."https://github.com/prj786/libewe"] libewe = { path = … }`); app/Cargo.toml pins main
`60830c3`. Before a release the branch is merged to libewe main and both pins move to it.

- **Resident apps** (`app/mod.rs`): `App::start_hidden(&Args)`; `Core::open_main_window()`;
  `Activate` opens the main window when there is none; with `exit_on_close` off, closing the
  last window forgets the main window (the next main-kind window is the main one again).
- **Side nav**: `NavItem::badge_tone(Tone)` — the count solid in a tone (ewe Sync's warning /
  danger counts); in the compact rail the count stays on the icon (`with_badge`), as the page's
  `.nav-count` did below 720px (libewe dropped it).
- **List row**: `ListRow::wrap(bool)` — title and description wrap instead of ending in an
  ellipsis (settings rows: the page's `.page .ewe-row__desc { white-space: normal }`).
- **Avatar**: `Avatar::px(side)` — a side between the steps (the account row's 40px
  `control-xl`); the initials take the next step's font.
- **Meter**: `Meter::bare()` — the track alone (the account row's free-space meter).

Checked on the branch: libewe's tests pass, clippy and fmt clean, the gallery goldens 32 of 34
match — the two focus shots differ on this box with libewe main's own sources too (the focus
page's Japanese line takes the machine's fallback face, libewe AGENTS.md).

**Phase 2d** — branch `feat/sync-port-polish` off `feat/sync-port` (`0bb49d1`), worktree
`.wt/libewe-sync-polish`, local. The 2d app branch (`sync/narrow`) builds against it (its own
`.cargo/config.toml`); the other phase-2 branches against `feat/sync-port`, which this branch
contains, so merging it into `feat/sync-port` first is a fast-forward and every branch builds.
Each addition is opt-in or invisible where it fits: the gallery goldens did not move.

- **Rich text tests can read** (`widget::rich`): `ewe::widget::rich_text` / `rich_text!` /
  `Rich` are now libewe's — iced's rich text, drawn as iced draws it, reporting its whole line
  and each span to widget operations, so `has_text("Sam")` finds a bold name and a toast's
  `**bold**` part is found too (the toast, Markdown and the Bluetooth card use it). The app's
  Overview uses it (`ewe::widget::{Rich, rich_text, span}`, no longer `ewe::iced::widget`).
- **Avatar**: `Avatar::accent()` — the accent wash for an icon too (the rail signed out).
- **List row**: `ListRow::wrap_trailing(bool)` — the trailing part drops to its own line under
  the text, at the row's start, when the text would be narrower than `list::text_basis()`
  (`6 × control-md`) beside it: CSS `flex-wrap: wrap` with the text's `flex: 1 1 basis`
  (a small layout widget, `Fold`; wide enough, the row is drawn as before).
- **Page**: `Page::narrow(bool)`, `widget::NARROW_BELOW` (480), `Core::narrow()` — 16px sides
  instead of 24, the title wraps.
- **Inline alert**: the actions wrap onto another line when they don't fit (always; nothing
  moves while they fit).
- **Card**: `Card::in_pane(bool)` — `surface-overlay` at rest, as the pane's lists: the page's
  `.ewe-appwin__pane .ewe-card` (ewe Settings and Komble have the same rule). Phase 1 drew
  Overview's three cards on `surface-raised`, the pane's own fill, so they did not stand off
  it as 0.18's do.
- API.md ("The narrow tier", `rich_text`, the avatar's wash, `in_pane`) and GUIDE.md
  (`core.narrow()`, `has_text`) say so; a test for each (`tests/content.rs`, `test.rs`).

**Phase 3** — on `feat/sync-port` itself (the merged branch: resident apps, row centring,
sync-port-polish, sync-folders), worktree `.wt/libewe-sync`, local, each with a test; libewe's
tests, clippy and fmt green, the gallery goldens 32 of 34 (the two `focus-*` as before):

- `6851dec` **list**: a folding row (`ListRow::wrap_trailing`) laid out with no width bound (a
  horizontal scrollable's content) kept `limits.max().width` = infinity as its width, the
  trailing part at x = inf; it now keeps one line at its natural width (the text at its basis).
- `449149a` **text_field**: a turned-off `secure` field drew its value as plain text — the
  Account sign-in showed the password in clear under "Signing in…" (Mail's sheet had a local
  workaround, gone). It now draws a dot a character, as the input does.

### Gaps found, not changed (for the lead)

- **iced borders take no layout space**: a list well, an alert and a card with a 1px border are
  2px shorter than the CSS box (`border-box` adds the border): every well on Overview is 2px
  shorter than 0.18's. Fix in libewe (pad by the border width) — goldens move, and ewe Files'
  look with them: left as it is (2d), a decision for the lead/owner.
- **Overlines are upper-cased** by `typography::overline`; the apps' vendored
  `components.css` says "no `text-transform: uppercase` anywhere: overlines keep their letters"
  while the design bundle has `uppercase`. ewe Sync draws its own (`style::group_header`);
  the lead/owner decides which is right (2d left it: changing it moves every golden).
- The page's scrollbar is always drawn when the page overflows; WebKit's overlay bar is hidden
  until you scroll (as in ewe Files' known differences). iced 0.14's scrollable has no
  auto-hiding mode and libewe adds none: left as it is (2d).

## Known differences (final, phase 3)

Every scene beside 0.18 in both themes (phase 3: 85 scenes and 22 narrow ones × 2 themes, the scratchpad's
`sync-port/p3/side/`) matches but for these. The phase-2 lists below are kept as they were
written; this is the one that holds.

**libewe's draw, for the lead / owner** (changing them moves libewe's goldens or ewe Files):

- Wells, alerts and cards with a 1px border are 2px shorter (iced borders take no layout space),
  so everything under the first well sits a few px higher.
- Overlines have no letter-spacing (iced has none).
- The page's scrollbar shows while the page overflows (WebKit's overlay bar hid until a scroll).
- A line of text may break a word earlier or later (cosmic-text): "Choose / which ones", the
  signed-out card's "keyboard", Pictures' "· upload only ·" at 420px, Computers' "seen 2 min
  ago" at 600px.
- Dialogs (libewe's card): the focused button shows its ring at once (0.18: only after a key);
  the take-over and restore dialogs focus their primary button and Enter confirms (0.18 focused
  Cancel in every dialog). "Optional" beside Skip (libewe's field props; 0.18 "optional");
  mono fields keep the body size (0.18's `.ewe-mono` 13px); a mono field's placeholder is mono;
  the sheet's back and close buttons are 28px (0.18 24px); a field's disabled look is libewe's.
- The ⋯ button is not drawn pressed while its menu is open.
- The browser alert's tooltip showed over the whole alert (0.18: over its sentence); the alert
  went with ewe Browser in 0.19.2.
- The Details log is Geist Mono xs and not selectable.

**The app's, on purpose:**

- The rail shows "ewe Sync 0.18.0-beta" at its foot, as the Tauri app does (the devmock
  references have none).
- Overview's "See details" scrolls the folder's alert just into view (0.18 centred it).
- Mail: "Looking…" only before the first answer; autoconfig's spinner stops when its answer is
  stale; the Google note gets the space 0.18 lost ("click through. A mail account"); the Google
  page is read when the window opens and while it is up (0.18: every 30 s on every pane).
- A window that only reads (another ewe Sync keeps the folders: the installed 0.18 before the
  switch, or another session holding the runner lock): Folders says so in an info alert and every
  action that would change or run a folder is off — Add, the ⋯ items, Keep, Try again,
  suggestions, take over, Sync now, Bring everything back, Start syncing. 0.18 had no such state
  (two of them both ran). Overview only greys Sync now.

**References, not the app** (the 0.18 shots that did not reach their state): `machine-mine-dark`
(Overview), `machine-restore-dark` / `machine-newer-restore-*` (no dialog), `machine-loading-light`,
`account-refused-light` (blank), `account-reset-light`, `account-wrong-light` (not typed),
`narrow420-machine-newer-light` (loading); the scrub's "example.net" for tab.digital; a rail
without its Folders count where 0.18's refresh waited on a never-answered mock call.

**Matched in phase 3** (were in the phase-2 lists): the < 480px tier on every pane (16px sides,
trails under their row where 0.18's flex-wrap put them — Pictures now stays on its line), the
group header at the content's edge on every pane, Mail's ⋯ menu end-aligned, Account's sign-in
card on `surface-overlay`, a password field turned off while signing in shows dots.

## Phase 2a: Folders (branch `sync/folders`)

The Folders pane, every state of Folders.svelte, FolderForm.svelte and RemotePicker.svelte:

```
folders.rs           the pane's State (sheet, menus, dialogs, suggestions + sizes, details,
                     all files), folders::Msg (ONE variant in the app's Message), its own Ask,
                     update + answered, `shown()` (the page's onMount: list + suggestions, a
                     waiting --add-folder, Overview's "Choose a copy"/"See details" focus),
                     the --shot= steps (folders::Shot), demo(), and the words (tildePath,
                     conflictInfo with its date, subline, the state badges, kind icons)
view/folders.rs      the page: Nextcloud-app alert, the list (rows, ⋯ menus through menu_at,
                     conflicts / errors under their row), Suggested + the whole account, the
                     note; `question()` (Stop syncing / Take over dialogs), `sheet()`
view/folder_form.rs  the add / change sheet and the account picker step
view/layout.rs       two CSS layouts iced lacks: `auto_grid` (repeat(auto-fill, minmax(..,1fr))
                     with stretched rows: Suggested) and `trail_wrap` (a row's flex-wrap below
                     480px: the trail drops under the text when the text would get < 168px)
tests/folders.rs     16 tests under ewe::test (every click, field, key and answer)
```

Back end: `Cmd::{FoldersPause, FoldersResolve, FoldersTakeover, FolderOpen, RemoteList}` (live:
sync-core's functions; mock: devmock.js's handlers). The local folder chooser is
`ewe::dialog::open_folder` (the portal; the mock answers `/home/sam/Work` as the devmock did).

Scenes (`--shot=`): `folders`, `folders-error`, `folders-app`, `folders-empty`, `folders-out`,
`folders-conflicts` (`conflicts=5`), `folders-menu` (Projects ⋯), `folders-add`, `folders-stop`
(Documents → Stop syncing…), `folders-conflicts-all` (Show all 5), `folders-details`
(Documents' Details), `folders-takeover` (the dialog), `folders-change` (Projects → Change…),
`folders-more` (Add → More options), `folders-browse` / `folders-browse-in` (Add → Browse… →
Documents), `folders-addfolder` (`--add-folder /home/sam/Work`); narrow with `--shot-width=600`
/ `420`. Extra 0.18 references for the states phase 0 lacked were taken with the same webshot
recipe (the scratchpad's `sync-port/p2-folders/ref/`, queries in `p2-folders/scenes.tsv`;
phase 0's `folders-stop` click had missed — `.ewe-menu__item--danger` is the selector).

Shared files the merge must know: `app.rs` (the scene block, `ShotStep::Folders`,
`Message::Folders`, `SyncApp::folders_page`, `say`/`renav` now `pub(crate)`, `folders::shown`
called from `on_show`, `go`, `activate` and the `show` event), `view/mod.rs` (the window's layers:
`modal(toaster(with_sheet(shell, sheet)), question)` with one match arm per pane — the other
panes add theirs), `model.rs` (`Folders::engines`), `backend.rs` / `mock.rs` (one block each;
the mock's suggestions now leave out connected folders, and Documents' engine words are the
devmock's again), `style.rs` (`group_header` is flush with its well, as `.ewe-section` is: every
pane's overlines move 8px left, matching 0.18).

**libewe** (branch `feat/sync-folders` off `feat/sync-port`, worktree `.wt/libewe-folders`,
commit `9babd97`, local; tests, clippy and the goldens as on `feat/sync-port`): `Sheet::on_back(_maybe)` (a back arrow before the title; Esc steps back; the close
button still closes) and `Sheet::footer_start` (a note at the footer's start: "4.1 GB free");
`Placement::BelowEnd` + `MenuLayer::placement` (a row's ⋯ menu end-aligned under its button,
as Menu.svelte placed it); `Textarea::mono`. Additive; anchor tests for `BelowEnd`.

Gotchas met:

- `tokio::time::sleep(d)` built outside the back end's runtime panics ("no reactor running"),
  even when passed to `rt::run`: build it inside (`rt::run(async move { sleep(d).await })`).
- A cell with `.height(Fill)` laid out under an infinite max height is infinitely tall (a click
  then says "not visible: y inf"); and iced's flex cannot stretch Fill-height children of a
  Shrink row inside a scrollable (the cross axis is compressed to 0). `auto_grid` lays a row
  out twice: natural heights, then every cell at the tallest.
- `ewe::test`'s pin is consumed by `.app()` and holds the scheme lock: build every view of a
  test with `test::dark().app(..)` (holding a pin and taking another deadlocks).
- `click_text` takes the first match: words the page and the sheet both show ("Documents") hit
  the page under the sheet; click words only the sheet shows.
- iced draws a text input's placeholder in the input's font; 0.18's `.ewe-mono::placeholder` is
  sans, so the path fields and Skip turn mono once they hold a value.

Known differences (2a), beyond phase 1's (wells and alerts 2px shorter — the suggestion cards
pad by their border, so they match):

- Below 480px the page keeps 24px sides (0.18: 16px; phase 2d), so at 420px Pictures' trail
  drops under its text where 0.18 keeps it on the line, and alert titles wrap a word earlier.
- The ⋯ button is not drawn hovered while its menu is open.
- Dialogs (libewe's card): the first focus shows its ring; the take-over dialog focuses Take
  over and Enter confirms, where 0.18 focused Cancel in every dialog (for the owner: the card
  or the page).
- "Optional" beside Skip (libewe's field props; 0.18: "optional"); mono fields keep the body
  size (0.18's `.ewe-mono` is 13px); the sheet's back and close buttons are 28px (0.18: 24px).
- The Details log is Geist Mono xs; the 0.18 reference drew a wider fallback mono in cage, so
  its lines break elsewhere.
- Overview's "See details" scrolls the folder's alert just into view (`focus::to`); 0.18
  centred it.

## Phase 3: integration (branch `int/sync-phase2`, 2026-12-06)

The four phase-2 branches merged by the lead (f6ba69f), then on this branch:

- **Parity**: every `--shot=` scene (`app::scene()`, 83, then 85 with the two passive ones) in
  both themes, plus the 22 narrow ones with references (`narrow420-*`, `narrow600-*`), shot from
  a `fast` build in sealed-off cage (`scratchpad/sync-port/p3/tools/shots.sh`; no stub was
  called by any scene) and looked at beside its 0.18 reference (`p3/ref/` = phase 0's `ref/`
  overlaid by every slice's `p2-*/ref/`; sheets in `p3/side/`). A pixel diff against each slice's
  own shots first (`p3/tools/diff.py`): the merge moved only what it meant to (the group header
  at the content's edge on Mail and Google, 2d's Overview). What phase 3 changed: the < 480px
  tier on Folders, Settings & apps, Account, Mail and Google (they built `page()` without its
  narrow tier: 24px sides, and Folders/Mail had their own trail-drop rows) — now `style::page(w)`
  and `style::row(title, w)` (libewe's `ListRow::wrap_trailing`), Folders' `trail_wrap` and
  Mail's rows through `accounts::line` gone, one breakpoint (`style::narrow`); Mail's ⋯ menu
  end-aligned (`Placement::BelowEnd`, as Folders); Account's sign-in card `in_pane`; the
  password shown in clear while signing in (libewe, above). `rich_text`/`span` come from
  `ewe::widget` everywhere (only Overview uses them). The final list: "Known differences".
- **The window's layers** (`view/mod.rs`): `toaster(modal(with_sheet(app_shell, sheet), dialog))`
  — a pane's sheet beside the page, one dialog dimming the whole window, toasts above both. The
  Settings and Account dialogs now return `None` off their pane, as Folders' and Mail's did.
- **Across panes** (0.18 unmounted a pane it left; a new window was a new page): every change of
  pane goes through `SyncApp::go` — the rail, Ctrl+1 … 7, a second launch's `--pane`, the
  conflict notification's `show`, Sync now's "remote-newer" (which now also reads Settings &
  apps' facts) — and `SyncApp::leave` drops what the pane left held: Folders' sheet, questions,
  menu, Details and Show all; Settings' restore dialog and Details; Account's dialog, error,
  keyring step and a password typed and never sent (zeroed); Mail's sheet (and its passwords),
  dialog and held menu. Closing the window leaves the next one on Overview with none of that and
  no toasts. A second launch while the window is opening only chooses the pane (`on_show` reads
  it). `--pane computers|settings` stay ignored, as 0.18's `parse_deep_link` refused them (the
  page's own names were for its URL hash).
- **Checked in cage** (the real back end, a sealed-off home; `p3/tools/resident3.sh`,
  `keys.sh`): `--hidden` (no window, 9.8 MB), then `--pane folders`, `--add-folder`,
  `--pane=mail`, a second `--hidden` (the window as it was), `--pane computers` (ignored) — each
  second launch exits 0 and the first process shows the window on its pane; a second process on
  another session bus with the same home stays passive ("another process runs the folders") and
  never pokes the bar; Ctrl+4 over the restore dialog switches to Computers and the dialog is gone
  (as 0.18), Ctrl+3 back shows none; Esc closes a dialog in one press (the first key wtype sends
  into a fresh cage is lost — a harness artifact: send a Shift first).
- **The review** (read-only, f6ba69f), fixed with a test each: 1 a passive process wrote (the
  folder list as `[] + new` for every computer) — `Service::stay_passive`, `folders::PASSIVE`, the
  window's actions off; 2 two bar feeds — `Bar::mute`; 3 a one-shot `--status`/`--check`/
  `--version` made the resident process passive — the guard reads the cmdline (and, beyond the
  review, only an `ewe-sync` keeping the same state folder counts, so a sealed-off shot beside the
  person's session is not passive); 4 Start syncing / a save before the folder list answered;
  5 passwords zeroed (`backend::forget`, zeroize, both `Secret`s, mail_login's stdin, cloud_login's
  line); 6 the event bus's receiver survives a re-made subscription; 7 `--add-folder`'s duplicate
  check normalises paths (lexically: the UI thread does no I/O); 8 libewe's folding row with no
  width bound; 9a `folders_resolve` under the run lock. Noted, not changed: 9b
  `notify_conflicts` holds a thread per notification until it is dismissed (`notify-send -A`
  waits; pre-existing, 0.18 does the same).
- **Tests**: `tests/panes.rs` (11), the sign-in dots in `tests/account.rs` / `tests/mail.rs`, the
  core's passive runner, muted bar, passive Sync now and the resolve lock, the guard's cmdline and
  environment, the bus lease, `forget`, `same_folder`. `cargo test --workspace`, clippy
  `-D warnings` and fmt green.
- **Harness**: `scripts/stubs.sh` (shot.sh and perf.sh share it; ewe-cloud/auth/mail answer
  "signed out"), `PERF_TOUR=1`.

Gotchas met:

- The guard scanned every process on the box: a shot or test in its own home beside the
  person's running ewe Sync went passive (its runner lock never exercised) — compare the state
  folder (`/proc/<pid>/environ`), not the name.
- `test::core()` has the main window in `core.windows`: a test of `window_closed` empties it
  first (the runtime forgets the window before it tells the app).
- `ui.messages()` consumes the `Ui`: bind it once (`let msgs = ui.messages();`).
- A unit test that reaches `save()`/`emit()` of a live `Runner` writes the person's
  `~/.local/state/ewe/`: build it with `Runner::blank()` and stop before (the resolve-lock test is
  dropped by its timeout before it would save).
- In cage, the first key wtype sends is lost; and `perf.sh`'s tour presses Ctrl+1 first, so the
  lost key costs nothing there.
- A shared libewe check and a perf run compete for the CPU: run perf alone (load < 2) and keep
  compiles for after.

## Phase 4: the switch — what changed (done 2026-12-06, 0.19.0-beta)

**libewe first.** Merge `feat/sync-port` (ff7990f + 6851dec + 449149a) into libewe main and
push; pin that rev in `app/Cargo.toml` (both `libewe` lines) and the root `[patch.crates-io]
iced_tiny_skia`; delete the local `.cargo/config.toml`; `cargo build --release --locked -p
ewe-sync` with the network-fetched libewe, then commit the `Cargo.lock` it writes.

**Removed** (git rm):

- the page: `src/` (App.svelte, app.css, components.css, tokens.css, `lib/` — with
  `lib/devmock.js`, which holds the owner's real address and host name —, `assets/`),
  `index.html`, `package.json`, `package-lock.json`, `vite.config.js`, `svelte.config.js`,
  `jsconfig.json`
- the Tauri app: `src-tauri/` (Cargo.toml, build.rs, tauri.conf.json, capabilities/, gen/,
  icons/, src/{lib,main,commands,page,tray,pointer,crash}.rs) and its entry in the root
  `Cargo.toml` `members`; the Cargo.lock loses tauri and WebKit's crates
- ~~`app/src/services/guard.rs`~~ **kept, narrowed** (the switch found it): after the update a
  person's 0.18 resident still runs until they log out, and it takes no runner lock, so a 0.19
  window opened before then would run a second folder runner. The guard now counts only an
  `ewe-sync` of another file (`/proc/<pid>/exe`'s inode is not ours — an update writes a new
  file); a process of this build never turns another passive (a second launch that has not
  handed over yet must not), the lock and the single instance answer for those. The window
  says "ewe Sync was updated — log out and back in to finish" (`guard::older_running`). It can
  go once no 0.18 can still be running.
- the CI step "Tauri npm and Rust versions agree", "Frontend", node setup and the apt packages
  (`libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev`)

**Moved first** (they live in what goes): `src-tauri/icons/{32x32,64x64,128x128,256x256}.png` →
`packaging/icons/hicolor/<s>x<s>/apps/io.github.prj786.ewe-sync.png` (and
`scripts/gen-icons.sh` writes there); `src/assets/GEIST-LICENSE`, `LUCIDE-LICENSE` →
`packaging/licenses/` (the binary embeds libewe's Geist and Lucide; libewe's
`assets/fonts/*-LICENSE` are the same texts).

**Renamed**:

- `app/Cargo.toml`: package `ewe-sync-next` → `ewe-sync`, `[[bin]] name = "ewe-sync"` (the lib
  stays `ewe_sync`); `cargo build -p ewe-sync`
- `App::ID` `"ewe-sync-next"` → `"ewe-sync"` (`app.rs`): the Wayland app id = `StartupWMClass` =
  `ewe-sync` (the shell's `focusWindowByClass("ewe-sync")`, ewe-game's class prefix), the single
  instance's bus name `org.ewe.ewe_sync_next` → `org.ewe.ewe_sync`, the app state folder
  `$XDG_STATE_HOME/ewe-sync-next/` → `$XDG_STATE_HOME/ewe-sync/` (overview.json, account.json,
  window.json — nothing to carry over: 0.18 kept those in WebKit's localStorage, so "Not now" on
  the welcome/first cards and the last server and name are asked once more)
- the words "ewe-sync-next:" in `init`'s two log lines; the module docs that say
  "until the switch"; `docs/SYNC-LIBEWE.md`'s layout and contract tables; README.md (build,
  `npm run tauri dev` → `cargo run -p ewe-sync`)
- `tests/smoke.sh`: no frontend build; `target/release/ewe-sync --check`

**PKGBUILD** (draft):

```sh
depends=(
  'wayland'                   # libewe opens libwayland-client (dlopen)
  'libxkbcommon'              # … and libxkbcommon, for the keyboard
  'python'                    # the ewe tools it drives are Python
  'libsecret'                 # secret-tool — the app password lives in the keyring
  'nextcloud-client'          # nextcloudcmd, the two-way engine (unchanged)
)
optdepends=(
  'ewe: the desktop this is the account app of (ewe-cloud, ewe-conf)'
  'rclone: one-way (upload / download only) folders'
  'vulkan-icd-loader: ICED_BACKEND=wgpu (the default is the tiny-skia software renderer)'
)
makedepends=('rust' 'cargo')
options=(!lto !debug)          # unchanged: ring's assembly and makepkg's LTO

build() {
  cd "$srcdir/$pkgname-${_tag#v}"
  cargo build --release --locked -p ewe-sync
}

package() {
  cd "$srcdir/$pkgname-${_tag#v}"
  install -Dm755 target/release/ewe-sync "$pkgdir/usr/bin/ewe-sync"
  install -Dm644 packaging/io.github.prj786.ewe-sync.desktop \
    "$pkgdir/usr/share/applications/io.github.prj786.ewe-sync.desktop"
  for s in 32 64 128 256; do
    install -Dm644 "packaging/icons/hicolor/${s}x${s}/apps/io.github.prj786.ewe-sync.png" \
      "$pkgdir/usr/share/icons/hicolor/${s}x${s}/apps/io.github.prj786.ewe-sync.png"
  done
  install -Dm644 packaging/ewe-sync.svg \
    "$pkgdir/usr/share/icons/hicolor/scalable/apps/io.github.prj786.ewe-sync.svg"
  install -Dm644 packaging/ewe-sync.service "$pkgdir/usr/lib/systemd/user/ewe-sync.service"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
  install -Dm644 packaging/licenses/GEIST-LICENSE "$pkgdir/usr/share/licenses/$pkgname/GEIST-LICENSE"
  install -Dm644 packaging/licenses/LUCIDE-LICENSE "$pkgdir/usr/share/licenses/$pkgname/LUCIDE-LICENSE"
}
```

`webkit2gtk-4.1`, `gtk3` and `libayatana-appindicator` (no tray since 0.13 anyway) leave
`depends`, `nodejs` and `npm` leave `makedepends`. libX11 / libxcb are opened too (winit's X11
probing; every ewe install has them through mesa) — add `libx11` only if a minimal install
lacks it. `.github/workflows/release.yml`: `pacman -Syu --needed git rust pkgconf github-cli`
(drop `nodejs npm webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg openssl`); the rest of the
job is unchanged. `ci.yml`: checkout, rust-toolchain, rust-cache, the "Rust" step
(`fmt --check`, `clippy --locked -D warnings`, `test --locked`) and "Shell syntax".

**Unchanged** (the contracts hold, nothing in ewe changes): `/usr/bin/ewe-sync`; the desktop
entry (`Exec=ewe-sync`, `StartupWMClass=ewe-sync`, the icon name); `ewe-sync.service`
(`ExecStart=/usr/bin/ewe-sync --hidden` — its comment about GTK at logout can say "Wayland");
everything in ewe that runs or finds it: `dotfiles/quickshell/Globals.qml` (focus by class,
`execDetached(["ewe-sync"])`), `IpcHub.qml` / `Bar.qml` (the `sync state` verb),
`hypr/scripts/{autostart,power,warmup}.sh` (the unit, `/usr/bin/ewe-sync`), `bin/ewe-game`
(`ewe-sync.service`, class prefix `ewe-sync`), `plugins/ewe.mail/Inbox.qml` (`ewe-sync --pane
google`), `plugins/ewe.companion/Service.qml` (the desktop id), `phases/20-packages.sh`
(`install_release_pkg ewe-sync`); ewe Files' "Keep in your account…" (`--add-folder`), ewe
browser's `ewe-sync.ts`, ewe Settings (`--pane`); the files under `~/.local/state/ewe/`.

## Status

- 2026-12-14: **0.19.2-beta**, branch `chore/retire-ewe-browser`: ewe Browser (the Electron
  `ewe-browser`) is retired and ewe Web (Firefox-based, ewe's browser since ewe 0.54) has no
  account sync yet, so the Overview loses the ewe Browser row and its switch, its "couldn't
  sync" alert (and the alert's tooltip), the signed-out promise's line, and Welcome back's line;
  the back end loses `browser_status` (it read `~/.config/ewe-browser/sync/status.json`,
  `sync.browser` and whether `ewe-browser` is on PATH) and the restore preview's look at
  `ewe/browser/` in the account; `sync.browser` leaves the keys the window may set, and a
  connected folder opens with `xdg-open` (ewe Browser was the file manager when installed).
  ewe Sync never synced the browser itself, so no job stopped; Sync now still writes
  `sync-now`. Nothing in the account or the home folder is touched: ewe Browser's
  `ewe/browser/` (bookmarks, history, settings, open tabs) stays where it is.
- 2026-12-06: **phase 4, the switch** (the owner: "yes release sync"), branch
  `feat/libewe-switch`, **0.19.0-beta**: libewe `feat/sync-port` merged to libewe main
  (prj786/libewe#2, `b5d53c6`, with a rustdoc link fix) and pinned (both lines of
  `app/Cargo.toml`, the root `[patch.crates-io] iced_tiny_skia`); the local `.cargo/config.toml`
  gone; the page and the Tauri app removed, the icons and font licences in `packaging/`;
  package, binary and app id `ewe-sync`; PKGBUILD/CI/release without Node, WebKit, GTK or
  appindicator (the package installs the same files at the same paths; the binary links libc,
  libm and libgcc_s only). The guard was **kept and narrowed** (see "Phase 4"): proven sealed
  off — 0.18 `--hidden` then the new build in one home → the new one reads ("an older ewe Sync
  still runs"); two processes of the same new file on two buses → the second reads through the
  lock, not the guard. The Cargo.lock lost tauri and WebKit (−2,800 lines).
- 2026-12-06: **phase 3 integrated** on `int/sync-phase2` (merge f6ba69f + the commits after it;
  libewe `feat/sync-port` 6851dec, 449149a): parity of 85 scenes + 22 narrow ones × 2 themes (214 shots)
  beside 0.18 (`scratchpad/sync-port/p3/side/`), the narrow tier on every pane, Mail's menu
  end-aligned, the sign-in card in the pane's colour, the password no longer in clear while
  signing in; panes that let go of what they held (`go`/`leave`), the window closed and opened
  a new page, the dialogs bound to their pane; the read-only review's findings 1–9a fixed with a
  test each (a passive process wrote the folder list; two bar feeds; the guard; Start syncing
  before the list; passwords zeroed; the bus; --add-folder paths; the folding row; resolve under
  the run lock); the resident runtime, second launches, the passive second process, Ctrl+N over
  a dialog and Esc checked in cage; measured back to back with 0.18 ("Measured": 131 vs 481 ms
  to a painted window, 21 vs 317 MB, 9 vs 28 MB hidden, 23 vs 328 MB after every pane); the
  switch written out ("Phase 4"). **Next**: the owner's word on the differences libewe draws
  ("Known differences"), then phase 4.
- 2026-12-06: phase 0 — plan, contract inventory, reference shots of 0.18 (36 scenes × 2
  themes), worktree `.wt/sync-libewe` on `feat/sync-libewe`.
- 2026-12-06: **phase 1 built** on `feat/sync-libewe` (needs libewe `feat/sync-port`, see
  "libewe changes"): `ewe-sync-core` with the Tauri app on top of it (`tauri build
  --no-bundle` proven in the workspace, `--status` checked), the libewe app with the rail,
  Overview in every state (signed out, needs you, offline, welcome back, first computer,
  syncing, toast) and Computers (list, empty, signed out, loading); the resident runtime
  (`--hidden`: no window, 8 MB; a second launch hands over and opens the window on its pane —
  proven in cage on the real back end), single instance, the flags, `--version` JSON,
  `--status`, `--check`, the `--shot=` scenes, 26 tests in the app (`model`, `launch`, `mock`,
  `avatar`, `tests/ui.rs`) + 27 in the core. Shots of every phase-1 scene beside 0.18's in both
  themes match but for "Known differences". **Next**: phase 2 (2a–2d in parallel), then
  phase 3.
- 2026-12-06: **phase 2d built** on `sync/narrow` (off `feat/sync-libewe`; needs libewe
  `feat/sync-port-polish`, see "libewe changes"): the < 480px tier for the rail, Overview and
  Computers through `style::{narrow, page, row}` (the other panes use the same: "How to add a
  pane's piece"), the welcome card's outline (`style::accent_outline`), the cards on
  `surface-overlay`, the signed-out rail avatar on the accent wash, the browser alert's
  tooltip; 8 tests in `tests/narrow.rs`. Shots at 420 and 600 (and 1280: nothing moved) beside
  0.18's in both themes match but for "Known differences" (the scratchpad's
  `sync-port/p2-narrow/side2/`).
- 2026-12-06: **phase 2b built** on `sync/account` (off `feat/sync-libewe`): **Settings &
  apps** (this computer; the backup and the last sync here; the two-computers decision — use
  the account's copy / keep this computer's (`conf_push --force`); the settings error with
  Details or Open Account; Back up this computer / Sync now; Auto-sync; Restore… and its
  dialog, Restoring…) and **Account** (who, where and how much room; Sign out… and its
  dialog, then `after_sign_out`; signed out: access revoked, the keyring alerts with Reset
  the keyring → Sign out of the desktop now, the sign-in card — server, name, password, or
  the browser with `login-url` Open / Copy and Cancel — then `after_sign_in` and Overview;
  the providers). Pieces: `machine.rs` / `account.rs` (state, one `Message`, `Ask` and
  `ShotStep` variant each), `view/machine.rs` / `view/account.rs`, the Cmds `cloud_login`,
  `cloud_logout`, `keyring_reset`, `session_logout`, `after_sign_in`, `after_sign_out`,
  `conf_restore` as one block (and their mock answers: devmock.js's, `login=wrong`, and a
  sign-in or sign-out really changes the mock's account), `model::Busy::{SignIn, SignOut}`,
  `ThisMachine::ewe_version`. The password is typed into the pane's state only, goes to
  ewe-cloud's stdin as `backend::Secret` (its `Debug` says `Secret(…)`, its bytes are zeroed
  when it drops; `account::Msg::Password` and `Account` print no password) and is cleared
  once the sign-in worked; ewe-cloud keeps the app password in the keyring, nothing else is
  written. Scenes (any of them narrow with `--shot-width=420`; shot narrow: `machine`,
  `machine-newer`, `account`, `account-out`, `account-keyring`): `machine`,
  `machine-newer`, `machine-exists`, `machine-mine`, `machine-error`, `machine-details`,
  `machine-noprovider`, `machine-first`, `machine-out`, `machine-loading`, `machine-restore`,
  `machine-newer-restore`, `machine-restoring`, `machine-backing`, `account`, `account-out`,
  `account-keyring`, `account-unavailable`, `account-refused`, `account-revoked`,
  `account-offline`, `account-signout`, `account-signingout`, `account-reset`,
  `account-empty`, `account-wrong`, `account-signing`, `account-browser`. 0.18 references for
  the states phase 0 had none of come from the same recipe plus a JS step that types into the
  form (the scratchpad's `sync-port/p2-account/tools/webshot2.py`, `ref/`); every scene beside
  0.18 in both themes (`p2-account/side/`) matches but for the differences below. 22 tests in
  `tests/account.rs` (fields, Enter, buttons, both dialogs and Esc, the answers, the mock) +
  unit tests in `machine.rs` / `account.rs`.
  - **Shared files touched**: `app.rs` (the hooks: fields, `new`, `demo` reads this computer
    signed out too, `go`/`on_show`/`activate` ask `this_machine` on Settings & apps, `init`
    loads `account.json`, the `update`/`answered`/`Shot` arms, `scene()` — the `machine` and
    `account` lines moved into the 2b block; `ask`/`say`/`refresh` are `pub(crate)`),
    `view/mod.rs` (the dialog layer: `toaster(modal(app_shell, dialog))` — a dialog dims the
    rail too and toasts stay above it, the page's z-order), `style.rs` (**the group header
    sits at the content's edge**: 0.18's `.ewe-section` has no padding, phase 1 drew every
    group header on every pane 7px right of 0.18's), `model.rs`, `lib.rs`, the blocks in
    `backend.rs` / `mock.rs`.
  - **Differences left**: the restore dialog gives the primary button the focus and Enter
    restores (libewe's `dialog`; 0.18's Dialog.svelte focused Cancel in every dialog), and a
    dialog's autofocused button shows its ring at once (0.18's only after a key); the error
    log is not selectable; below 480px the page keeps 24px sides (phase 2d), rows keep their
    trail on the line (no row of these panes wraps at 420px in 0.18 either: the text's 168px
    basis fits); phase 1's wells and alerts 2px shorter and the overline's tracking (iced has
    no letter-spacing). In the references the tab.digital provider reads "example.net" (the
    phase-0 scrub replaced it); `machine-loading`'s 0.18 rail lost its Folders count because
    0.18's refresh waited on the never-answered `conf_sync_status` (the mock, not the app).
  - **libewe wants** (app-side copies for now, in `view/machine.rs`): `InlineAlert` with a
    body under its description (the error log) and wrapping actions (`.ewe-alert__actions {
    flex-wrap }`, iced's `Row::wrap`); a confirmation `Dialog` that is not danger but gives
    Cancel the focus and leaves Enter alone; a primary `Button` that is off *and* shows a
    spinner (0.18's `<button disabled>` Signing in…; `loading` keeps the variant's look); a
    ghost button in `danger` (Sign out…); selectable mono text for logs.
  - **Gotchas**: `Pinned::app` consumes the pin — a test that draws twice pins twice
    (`test::dark().app(..)`); WebKit reference steps race the page's mount — type and click
    from 1.4 s on; `cargo fmt` after a change, and never commit the `Cargo.lock` the local
    libewe patch rewrites (its `source` lines go).

- 2026-12-06: **phase 2c built** on `sync/mail` (Mail + Google). Mail: the accounts with their
  ⋯ menu (Change…, Remove…), "Password missing", the unread check (checking, the list, none,
  can't check), the add/change sheet (email first, autoconfig 450 ms after the last key until a
  server is typed, the Gmail alert, autoconfig's note, Servers with the port following the
  security, the errors, Signing in…), the remove dialog; Google: the client file's two steps
  (valid / not usable / missing, the path's copy, the console), the connection (nothing yet,
  not connected, waiting with the consent page's Open/Copy, the account with Gmail, its
  permission and Reconnect, Drive), the connect error. Code: `app/src/mail.rs` and
  `app/src/google.rs` (state, `Msg`, `Ask`, `Shot`, update, answers — `impl SyncApp` there),
  `view/mail.rs`, `view/google.rs`, `view/accounts.rs` (what both draw alike), `tests/mail.rs`
  (30 tests: every menu item, sheet field, dialog, Esc order, Tab, the menu by keyboard); the
  app hands over with `Message::Mail|Google`, `Ask::Mail|Google`, `ShotStep::Mail|Google`, one
  hook `accounts_entered(was)` (in `go`, `on_show`, `activate`) and Google in `refresh()` while
  its pane is up. Back end: `Cmd::Mail*`/`Google*` (one block), the mock's answers (one block;
  new parameters `unseen=0|error`, `google=ready`, `gclient=invalid`, `gmail=none`, `calendar=read`,
  `gmailstate=scope`, `google_fail=1`), `sync_core::accounts::google_picture` (the profile's
  picture, https only, ≤ 4 MB, raster by its bytes — the page drew `<img src>`). Passwords are
  `mail::Secret` (no `Debug`), go to `ewe-mail` on stdin only and leave with the sheet. Scenes:
  `mail`, `mail-{empty,many,loading,add,add-servers,add-gmail,add-error,add-smtp,signing,menu,
  change,remove,checking,unread,unread-none,unread-error}`, `google`, `google-{out,invalid,ready,
  waiting,error,read,none,scope}`; narrow: `--shot=mail|google|mail-many --shot-width=420`.
  Shots of every scene beside 0.18 in both themes (`ref/` for the six phase-0 scenes; the
  rest from the same page with a patched copy of the scrubbed devmock: the scratchpad's
  `sync-port/p2-mail/{ref,new,side}`) match but for:
  - libewe's menu opens start-aligned under the ⋯ (0.18: end-aligned); the group header's
    overline is 8px in (`style::group_header`; 0.18 has it flush with the well — every pane);
    wells 2px shorter (borders take no layout); the remove dialog's Cancel shows its focus
    ring (libewe's alert dialog focuses it; WebKit showed no ring without a key press);
    the add sheet's Email field shows its focus (0.18 focused it too; the headless page had
    no window focus); a field's disabled look is libewe's
  - on purpose: "Looking…" only before the first answer (0.18 showed it on every visit while
    it read again; the list known stays); the Google note gets the space 0.18 lost ("click
    through. A mail account"); autoconfig's spinner stops when its answer is stale (0.18 left
    it spinning); the Google page is read when the window opens and while it is up (0.18:
    every 30 s on every pane); Gmail's address in the mock is `sam@example.net` (phase-0's
    `ref/google-*` show the scrub's `sam.doe@gmail.com`)
  - narrow (< 480px): rows drop their trail under the text where it doesn't fit, as 0.18
    did (`view::accounts::line`, a local `ListRow` with that rule); the page keeps 24px sides
    (2d)
  - gotchas: `on_show` can run twice for one window (`Started` and `window_opened`): what
    resets a pane on "the window came up" runs only on the first (`shown` was false); a
    `--shot=` step that lands before the window exists leaves a sheet off the edge (its slide's
    frames are lost) — `Message::Shot` now waits for the window; under load (the dev box at
    load 20) a debug build needs `SHOT_WAIT=6`, or the mock's answers miss the grab
  - **libewe wants** (none blocking): `ListRow` with an element as description and the
    narrow trail drop (then `accounts::line` goes); `Placement::BelowEnd` for a row's ⋯ menu;
    an inline alert without a title; a step dot outside a Step indicator; **a disabled
    `TextField` draws its value as plain text even when `secure`** (the sheet shows dots
    itself while signing in — fix in libewe)
- 2026-12-06: **phase 2a built** on `sync/folders` (needs libewe `feat/sync-folders`, see
  "Phase 2a"): the Folders pane in every state — list, states, ⋯ menus, conflicts (one, many,
  all), errors with Details, the Nextcloud-app alert and take-over dialog, Stop syncing, Suggested
  and the whole account, the add / change sheet with the portal chooser, the account picker,
  Keep in step and More options, `--add-folder`, the narrow rows; 18 scenes, side by side with
  0.18 in both themes (20 × 2 shots), matching but for "Known differences (2a)"; 16 tests in
  `tests/folders.rs` + 4 in `folders.rs`.
