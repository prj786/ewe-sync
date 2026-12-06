# Sourced by shot.sh and perf.sh: the stand-ins a sealed-off run of ewe Sync
# (either build) finds instead of anything that reaches the person's session,
# keyring, account or a server. docs/SYNC-LIBEWE.md, "Shots".
#
#   make_stubs <home>
#
# - <home>/stubs/<name> for the programs ewe Sync starts by name (first on
#   PATH): qs, notify-send, nextcloudcmd, rclone, secret-tool, xdg-open,
#   ewe-browser, ewe-safe, ewe-safe-app, nextcloud, and the ewe tools by name
# - <home>/no-tools/bin/<tool> for the ewe tools ewe Sync runs as
#   `python3 <tool>` from $EWE_REPO/bin (EWE_REPO=<home>/no-tools): ewe-cloud,
#   ewe-auth, ewe-mail answer as the real ones do in an empty home (signed
#   out, no client, no mail account); anything else they are asked says
#   {"ok": false}. ewe-conf, ewe-files and ewe-plugin are not there: they come
#   from /usr/bin and read the empty home.
# Every stub appends its argv to <home>/stub.log.
make_stubs() {
  local home=$1 s
  mkdir -p "$home/stubs" "$home/no-tools/bin"
  for s in qs notify-send nextcloudcmd rclone secret-tool xdg-open ewe-browser ewe-safe ewe-safe-app \
    nextcloud ewe-cloud ewe-auth ewe-mail; do
    printf '#!/bin/sh\necho "%s $*" >> "%s/stub.log"\nexit 0\n' "$s" "$home" > "$home/stubs/$s"
    chmod +x "$home/stubs/$s"
  done
  for s in ewe-cloud ewe-auth ewe-mail; do
    cat > "$home/no-tools/bin/$s" <<EOF
import json, sys
with open("$home/stub.log", "a") as f:
    f.write("$s " + " ".join(sys.argv[1:]) + "\n")
args = " ".join(sys.argv[1:2])
answers = {
    ("ewe-cloud", "status"): {"ok": True, "signed_in": False, "server": "", "user": "",
        "display_name": "", "email": "", "quota": {}, "keyring": True,
        "keyring_state": "missing", "keyring_locked": False},
    ("ewe-auth", "status"): {"configured": False, "client": "", "keyring": True,
        "keyring_state": "missing", "keyring_locked": False, "signed_in": False,
        "scopes": [], "mail": "none", "profile": None},
    ("ewe-mail", "status"): {"ok": True, "configured": False, "count": 0},
    ("ewe-mail", "accounts"): {"ok": True, "accounts": []},
}
print(json.dumps(answers.get(("$s", args), {"ok": False, "error": "stub"})))
EOF
  done
}
