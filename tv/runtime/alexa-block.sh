#!/bin/sh
set -eu
ROOT=${ALEXA_BLOCK_ROOT:-}
DIR=$ROOT/var/lib/openhome-tv
EMPTY=$DIR/alexa-empty
NOEXEC=$DIR/alexa-noexec
LEDGER=$ROOT/tmp/openhome-alexa-mounts
BLOCK_DIR=$ROOT/var/preferences/com.webos.applicationManager/blockedSystemAppList
LS=${ALEXA_BLOCK_LUNA_SEND:-/var/lib/pearwebos/luna-send-n}
LS_CONTROL=${ALEXA_BLOCK_LS_CONTROL:-/usr/sbin/ls-control}
MOUNTS=${ALEXA_BLOCK_MOUNTS:-/proc/mounts}
PROC=${ALEXA_BLOCK_PROC:-/proc}
APPS="amazon.alexa.view amazon.alexapr"

lock_apps() {
    rc=0
    for id in $APPS; do
        reply=$(timeout -t 10 "$LS" -a com.webos.service.packagemanager -n 1 \
            luna://com.webos.applicationManager/lockApp "{\"id\":\"$id\",\"lock\":$1}" 2>&1) || true
        if ! printf '%s\n' "$reply" | grep -q '"returnValue":true'; then
            printf '%s\n' "$reply" >&2
            rc=1
        fi
    done
    return "$rc"
}

sync_blocked_list() {
    [ -d "$BLOCK_DIR" ] || return 0
    node - "$1" "$BLOCK_DIR" "$DIR" $APPS <<'JS'
const fs = require("fs");
const [mode, dir, backups, ...apps] = process.argv.slice(2);
function read(file) {
    const data = JSON.parse(fs.readFileSync(file, "utf8"));
    if (!Array.isArray(data.blocked_system_applist)) throw new Error("Invalid app list");
    return data;
}
for (const name of fs.readdirSync(dir).filter(name => name.endsWith(".json"))) {
    const file = dir + "/" + name;
    const backup = backups + "/blocked-system-applist-" + name + ".orig";
    const tmp = file + ".tmp." + process.pid;
    try {
        const stat = fs.lstatSync(file);
        if (!stat.isFile()) continue;
        const data = read(file);
        const ids = data.blocked_system_applist;
        if (mode === "apply") {
            const missing = apps.filter(id => !ids.includes(id));
            if (!missing.length) continue;
            if (!fs.existsSync(backup)) fs.copyFileSync(file, backup, fs.constants.COPYFILE_EXCL);
            read(backup);
            data.blocked_system_applist = ids.concat(missing);
        } else {
            if (!fs.existsSync(backup)) continue;
            const original = read(backup).blocked_system_applist;
            const kept = ids.filter(id => !apps.includes(id) || original.includes(id));
            if (kept.length === ids.length) continue;
            data.blocked_system_applist = kept;
        }
        fs.writeFileSync(tmp, JSON.stringify(data) + "\n", {flag: "wx", mode: 0o600});
        fs.chownSync(tmp, stat.uid, stat.gid);
        fs.chmodSync(tmp, stat.mode & 0o777);
        fs.renameSync(tmp, file);
    } catch (error) {
        console.error("Could not update " + name, error.message);
        process.exitCode = 1;
    }
}
JS
}

same_inode() { [ "$(stat -c '%d:%i' "$1")" = "$(stat -c '%d:%i' "$2")" ]; }
mask() {
    source=$1 target=$2
    [ -e "$target" ] || return 0
    if ! same_inode "$source" "$target"; then
        if awk -v p="$target" '$2 == p {found=1} END {exit !found}' "$MOUNTS"; then
            echo "Refusing foreign mount: $target" >&2
            return 1
        fi
        mount --bind "$source" "$target" || return 1
    fi
    grep -qFx "$source $target" "$LEDGER" 2>/dev/null || printf '%s %s\n' "$source" "$target" >> "$LEDGER"
}

if [ "${1:-apply}" = restore ]; then
    status=0
    if [ -f "$LEDGER" ]; then
        remaining=""
        while read -r source target; do
            [ -n "$source" ] || continue
            if [ -e "$source" ] && [ -e "$target" ] && same_inode "$source" "$target"; then
                if ! umount "$target"; then
                    status=1
                    remaining="${remaining}${source} ${target}
"
                fi
            fi
        done < "$LEDGER"
        if [ -n "$remaining" ]; then
            printf '%s' "$remaining" > "$LEDGER"
        else
            rm -f "$LEDGER"
        fi
    fi
    sync_blocked_list restore || status=1
    lock_apps false || status=1
    timeout -t 15 "$LS_CONTROL" scan-services || status=1
    echo "Alexa payload masks removed; disable boot hook to keep them removed."
    exit "$status"
fi
[ "${1:-apply}" = apply ] || { echo "usage: $0 [apply|restore]" >&2; exit 2; }
mkdir -p "$EMPTY"
chmod 555 "$EMPTY"
[ -f "$NOEXEC" ] || : > "$NOEXEC"
chmod 000 "$NOEXEC"

status=0
lock_apps true || status=1
for id in $APPS; do
    timeout -t 10 "$LS" -n 1 luna://com.webos.applicationManager/closeByAppId "{\"id\":\"$id\"}" >/dev/null 2>&1 || true
done
sync_blocked_list apply || status=1

for base in \
    "$ROOT/usr/palm/applications" \
    "$ROOT/media/system/apps/usr/palm/applications" \
    "$ROOT/media/cryptofs/apps/usr/palm/applications" \
    "$ROOT/media/developer/apps/usr/palm/applications" \
    "$ROOT/mnt/otncabi/usr/palm/applications" \
    "$ROOT/mnt/otycabi/usr/palm/applications" \
    "$ROOT"/var/palm/jail/*/usr/palm/applications \
    "$ROOT"/var/palm/jail/*/media/system/apps/usr/palm/applications \
    "$ROOT"/var/palm/jail/*/media/cryptofs/apps/usr/palm/applications \
    "$ROOT"/var/palm/jail/*/mnt/otncabi/usr/palm/applications \
    "$ROOT"/var/palm/jail/*/mnt/otycabi/usr/palm/applications; do
    for id in $APPS; do
        [ ! -d "$base/$id" ] || mask "$EMPTY" "$base/$id" || status=1
    done
done
for base in "$ROOT/usr/sbin" "$ROOT"/var/palm/jail/*/usr/sbin; do
    for executable in amazon-alexa-adapter amazon-alexa-vsk; do
        [ ! -f "$base/$executable" ] || mask "$NOEXEC" "$base/$executable" || status=1
    done
done

for pair in 'plugin amazon-alexa-adapter' 'vsk amazon-alexa-vsk'; do
    set -- $pair
    target=$ROOT/usr/share/luna-service2/services.d/amazon.alexa.adapter.$1.service
    replacement=$DIR/alexa-$1.service
    [ -f "$target" ] || continue
    if [ ! -f "$replacement" ]; then
        sed 's|^Exec=.*|Exec=/bin/false|' "$target" > "$replacement.tmp" && mv -f "$replacement.tmp" "$replacement" || {
            rm -f "$replacement.tmp"
            status=1
            continue
        }
    fi
    mask "$replacement" "$target" || status=1
done

timeout -t 15 "$LS_CONTROL" scan-services || status=1

for proc in "$PROC"/[0-9]*; do
    [ -d "$proc" ] || continue
    executable=$(readlink "$proc/exe" 2>/dev/null || true)
    case "$executable" in
        */usr/sbin/amazon-alexa-adapter|*/usr/sbin/amazon-alexa-vsk)
            kill "${proc##*/}" 2>/dev/null || true ;;
    esac
done
echo "Alexa payloads, native executables and LS2 activation files masked."
exit "$status"
