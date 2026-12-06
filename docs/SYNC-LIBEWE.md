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
| `--pane <id>` / `--pane=<id>` | ids `overview folders machine machines account mail google` (public: never renamed with the labels; the page also took `computers`, `settings`) | ewe Files (`misc.rs`), ewe Settings, ewe browser (`ewe-sync.ts`), the shell |
| `--add-folder <path>` | absolute, no `..`; opens Folders with the add sheet filled | ewe Files' and ewe browser's "Keep in your account…" |
| `--status` | prints `sync-folders.json` (or a signed-in/out stand-in) as one JSON line, exit 0 | support, ewe browser |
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
| Sync now, everyone | `~/.local/state/ewe/sync-now` (epoch ms, atomic) — ewe browser watches it; `ewe-safe sync` for Safe |

**Files on disk** (`~/.local/state/ewe/` is this computer's and never syncs)

| file | r/w | contract |
| --- | --- | --- |
| `~/.local/state/ewe/sync-folders.json` | w | **public**: `{version: 1, updated_at, signed_in, account, auto, state, folders[{key,name,local,remote,mode,engine,state,last_sync,conflicts,error}], account_folder}` — ewe Files (`places.rs`), ewe browser (`snapshot.ts`), `ewe-files`, `ewe-portal` |
| `~/.local/state/ewe/ewe-sync.json` | rw | per-machine pair state (local override, pause, last run, conflicts, ETag), owned bookmarks, takeover record |
| `~/.local/state/ewe/ewe-sync.lock` | rw | **new**: the folder runner's exclusive lock (one runner per user; see "What is new") |
| `~/.local/state/ewe/ewe-sync-home/` | w | nextcloudcmd's private HOME: `.netrc` (0600, the app password never on argv), `exclude-*.lst` |
| `~/.local/state/ewe/nextcloud-app/` | w | the Nextcloud app's autostart entry after a takeover (kept, not deleted) |
| `~/.local/state/ewe/restore-preview-<pid>.conf` | rw | the account's ewe.conf for the restore preview, removed after reading |
| `~/.config/ewe/ewe.conf` | via `ewe-conf` only | keys `sync.enabled`, `sync.browser`, `sync.folders` (`[[sync.folders]]`), after sign-in `sync.provider/server/user/folder` — rule 1 |
| `~/.config/ewe/cloud.json` | r | the account's non-secret facts (ewe-cloud writes it) |
| `~/.config/ewe/oauth-client.json` | r | the person's own Google client (exists / parses) |
| `~/.config/gtk-3.0/bookmarks` | rw | a bookmark per connected folder that is not a user folder; only ewe-sync's own are ever removed |
| `~/.config/ewe-browser/sync/status.json` | r | ewe browser's sync state |
| `~/.config/Nextcloud/nextcloud.cfg`, autostart entries | r (moved on takeover) | the Nextcloud app's folders |
| app state | rw | **changes**: WebKit's localStorage (`ewe-sync.restoreDismissed`, `ewe-sync.startDismissed`) becomes `$XDG_STATE_HOME/<app id>/overview.json`; the window's size `window.json` (libewe) |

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
  logout`; `ewe-safe status|sync`, `ewe-safe-app`, `ewe-browser open <path>` / `xdg-open`.
- Environment: `EWE_REPO`, `EWE_FILES_MOUNT`, `EWE_SYNC_POLL_SECS`, `EWE_SYNC_START_DELAY_SECS`.

## Layout

```
Cargo.toml           one cargo workspace (resolver 2), one Cargo.lock (the old src-tauri one:
                     no locked version moved, tauri stays 2.11.5 for the npm pin), one target/;
                     the release profile; [patch.crates-io] iced_tiny_skia = libewe's at the
                     pinned rev
crates/sync-core     ewe-sync-core (lib sync_core): the back end, no UI toolkit — tools, cloud,
                     folders (the runner), remote (WebDAV), ncapp, overview, accounts, bar (the
                     bar's state machine), events (`Emit`), rt (its own tokio runtime), and
                     `Service` (bar + runner, the resident half)
src-tauri            the Tauri app until the switch: commands.rs (thin wrappers, the page's
                     command and argument names), page.rs (the page's theme and deep link),
                     tray.rs, pointer.rs, crash.rs
app                  the libewe app: package and binary `ewe-sync-next`, App::ID
                     "ewe-sync-next" until the switch (then `ewe-sync`); libewe from git,
                     pinned by rev (both lines of app/Cargo.toml)
src/, index.html …   the Svelte page (the spec) until the switch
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
                     scenes (`scene()`), SyncApp::demo (tests, previews)
model.rs             the back end's answers as types (Cloud, Folders, Browser, Safe, Machine…)
                     and stores.js in Rust: attention (Need), nav_counts, status_line,
                     folder_error, settings_error, fmt_bytes, fmt_time, Overview's row words
style.rs             the page's own rules libewe draws otherwise (group header in its own
                     letters, the rows' extra 2px, the secondary trail, the note)
services/backend.rs  Cmd (one per page command) → Live (sync-core on its runtime) or Mock
services/mock.rs     devmock.js in Rust (the same query parameters), scrubbed of real data
services/events.rs   the back end's Emit → one channel → Message::Event
services/launch.rs   the flags (the old parse_deep_link + the shot flags)
services/avatar.rs   the account's picture: data: URL → pixels on a worker (PNG/JPEG/GIF/WebP/SVG)
services/guard.rs    until the switch: is the installed ewe-sync already running?
services/trim.rs     malloc_trim 3 s after the window closes
view/mod.rs          app_shell(rail, pane) + toaster; --shot-width/height root
view/rail.rs         side_nav with toned counts + the footer (who, state line) + the version
view/overview.rs     Overview, every state
view/machines.rs     Computers
view/pending.rs      the phase-2 panes' headers (Folders, Settings & apps, Account, Mail, Google)
tests/ui.rs          the window under ewe::test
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
  another process holds it. Until the switch, `ewe-sync-next` also looks for a running
  `ewe-sync` (0.18 takes no lock) and then starts no runner of its own: its window still reads.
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
`dialog()` / `alert_dialog()` in `modal(..)` around the shell in `view/mod.rs`; sheets:
`with_sheet(..)`; menus: `menu_button(..)`.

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
cargo build --release -p ewe-sync-next
for v in dark light; do for scene in overview overview-out overview-needs overview-offline overview-new \
    overview-first overview-syncing overview-toast machines machines-empty machines-out machines-loading; do
  SHOT_WAIT=2.5 scripts/shot.sh target/release/ewe-sync-next $F/theme-$v $F/new/$scene-$v.png --shot=$scene
done; done
scripts/shot.sh target/release/ewe-sync-next $F/theme-dark $F/new/narrow600-overview-dark.png --shot=overview --shot-width=600
```

Scenes phase 1 answers: `overview`, `overview-out`, `overview-needs`, `overview-offline`,
`overview-new`, `overview-first`, `overview-syncing` (Sync now pressed, the answer never comes),
`overview-toast` (the first switch turned off: its toast), `machines`, `machines-empty`,
`machines-out`, `machines-loading`; the phase-2 panes answer `folders`, `machine`, `account`,
`mail`, `google` with their headers only.

## Measured (phase 1, 2026-12-06 — release, headless cage, dev box)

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

## libewe changes (branch `feat/sync-port` off libewe main `60830c3`, worktree `.wt/libewe-sync`, commit `6102170`, local)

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

### Gaps found, not changed (for the lead)

- **iced borders take no layout space**: a list well, an alert and a card with a 1px border are
  2px shorter than the CSS box (`border-box` adds the border): every well on Overview is 2px
  shorter than 0.18's. Fix in libewe (pad by the border width) — goldens move.
- **Overlines are upper-cased** by `typography::overline`; the apps' vendored
  `components.css` says "no `text-transform: uppercase` anywhere: overlines keep their letters"
  while the design bundle has `uppercase`. ewe Sync draws its own (`style::group_header`);
  the lead/owner decides which is right.
- `ewe::test`'s `has_text` does not see inside `rich_text` spans (bold names in a line, a
  toast's `**bold**`).
- An avatar with an icon is always neutral (the Avatar card); 0.18's rail drew the user icon
  on the accent wash when signed out.
- The page's scrollbar is always drawn when the page overflows; WebKit's overlay bar is hidden
  until you scroll (as in ewe Files' known differences).

## Known differences (phase 1)

- The rail shows "ewe Sync 0.18.0-beta" in Geist Mono at its foot, as the Tauri app does (the
  devmock references have none: `getVersion()` is Tauri's).
- Wells and alerts 2px shorter (above); the welcome card's border is `border-subtle`, 0.18's
  `accent-subtle`; the browser alert has no hover tooltip with the error's first line yet.
- Narrow < 480px: rows keep their trail on the line (0.18 wraps it under), the page keeps 24px
  sides (0.18: 16px) — phase 2d.
- Signed out, the rail's avatar is neutral grey (0.18: the accent wash).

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

## Status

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
- 2026-12-06: **phase 2a built** on `sync/folders` (needs libewe `feat/sync-folders`, see
  "Phase 2a"): the Folders pane in every state — list, states, ⋯ menus, conflicts (one, many,
  all), errors with Details, the Nextcloud-app alert and take-over dialog, Stop syncing, Suggested
  and the whole account, the add / change sheet with the portal chooser, the account picker,
  Keep in step and More options, `--add-folder`, the narrow rows; 18 scenes, side by side with
  0.18 in both themes (20 × 2 shots), matching but for "Known differences (2a)"; 16 tests in
  `tests/folders.rs` + 4 in `folders.rs`.
