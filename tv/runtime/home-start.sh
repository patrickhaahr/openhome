cold_start() {
    rm -f "$STAMP"
    rm -rf "$CKPT"
    old=$(home_pid)
    if [ -n "$old" ]; then
        kill "$old" || return 1
        ticks_left=30
        while [ "$(home_pid)" = "$old" ]; do
            [ "$ticks_left" -gt 0 ] || return 1
            sleep 1
            ticks_left=$((ticks_left - 1))
        done
    fi
    open_home
    ticks_left=45
    while [ "$ticks_left" -gt 0 ]; do
        current=$(home_pid)
        if [ -n "$current" ] && [ "$current" != "$old" ] && [ -d "$CKPT" ]; then
            sleep 8
            [ "$(home_pid)" = "$current" ] && [ -d "$CKPT" ] && return 0
        fi
        sleep 1
        ticks_left=$((ticks_left - 1))
    done
    return 1
}

start_launcher() {
    rm -f "$STAMP"
    umount_all
    mount_all
    for f in $(pear_files); do
        mounted "$APP/$f" || return 1
    done
    cold_start || return 1
    pear_id > "$STAMP"
    guard start
    log "OpenHome ready ($(cat "$STAMP"))"
}

cmd_on() {
    rm -f "$OFF"
    start_launcher && return 0
    log "OpenHome failed, restoring stock Home"
    go_stock
    touch "$OFF"
    return 1
}

cmd_boot() {
    [ ! -f "$OFF" ] || return 0
    if command -v flock >/dev/null 2>&1; then
        exec 8> "$DIR/boot.lock"
        flock -n 8 || return 0
    fi
    for attempt in 1 2; do
        if start_launcher; then
            boot_settings
            return 0
        fi
        log "OpenHome boot attempt $attempt failed"
    done
    go_stock
    return 1
}
