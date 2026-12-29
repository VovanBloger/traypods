# Run under setsid. Only a heartbeat from the paired PC keeps this session.
set -u
export LC_ALL=C
umask 077
player=/usr/bin/bluealsa-aplay
stock=/etc/init.d/S53bluealsa-aplay
lock=/tmp/mini2-audio-buffer.lock
dir=$3
peer=$2
own=''
pid() { pidof bluealsa-aplay 2>/dev/null || :; }
args() { tr '\000' ' ' <"/proc/$1/cmdline" 2>/dev/null; }
normal() {
    p=$(pid)
    case "$p" in ''|*[!0-9]*) return 1;; esac
    [ "$(readlink "/proc/$p/exe")" = "$player" ] &&
    [ "$(args "$p")" = "$player -M disable -S " ]
}
alone() {
    list=$(bluetoothctl devices Connected 2>/dev/null) || return 1
    [ "$(printf '%s\n' "$list" | cut -d' ' -f1,2)" = "Device $peer" ]
}
gone() {
    i=0
    while [ "$i" -lt 40 ]; do
        [ -z "$(pid)" ] && return 0
        usleep 50000
        i=$((i+1))
    done
    return 1
}
restore() {
    trap - EXIT
    trap '' HUP TERM INT
    rm -f ./active
    if [ -n "$own" ] && [ "$(pid)" = "$own" ] &&
       [ "$(readlink "/proc/$own/exe")" = "$player" ] &&
       [ "$(args "$own")" = "$player -M disable -S --pcm-buffer-time=60000 --pcm-period-time=20000 " ]; then
        kill -TERM "$own" 2>/dev/null
        gone
    fi
    n=0
    while [ "$n" -lt 5 ]; do
        [ -n "$(pid)" ] && break
        "$stock" start >/dev/null 2>&1
        usleep 250000
        n=$((n+1))
    done
    rm -f ./pulse ./finish ./active
    rmdir "$dir" "$lock"
}
[ "$(cat /sys/class/net/wlan0/address)" = "$1" ] || exit 1
[ "$(tr -d '\000' </proc/device-tree/model)" = 'Yandex Station Mini 2' ] || exit 1
[ -x "$stock" ] && [ ! -e /etc/bluealsa-aplay.conf ] && normal && alone || exit 1
info=$(bluetoothctl info "$peer") || exit 1
printf '%s\n' "$info" | grep -q '^[[:space:]]*Paired: yes$' || exit 1
printf '%s\n' "$info" | grep -q '^[[:space:]]*Blocked: no$' || exit 1
mkdir "$lock" || exit 2
mkdir "$dir" && cd "$dir" || { rmdir "$lock"; exit 3; }
trap restore EXIT
trap 'exit 4' HUP TERM INT
i=0
while [ ! -f pulse ]; do
    [ ! -f finish ] && [ "$i" -lt 60 ] || exit 0
    usleep 100000
    i=$((i+1))
done
[ ! -f finish ] && normal && alone || exit 0
"$stock" stop >/dev/null 2>&1 && gone || exit 5
"$player" -M disable -S --pcm-buffer-time=60000 --pcm-period-time=20000 </dev/null >/dev/null 2>&1 &
own=$!
usleep 150000
[ "$(pid)" = "$own" ] || exit 6
: >active
missed=0
while [ ! -f finish ] && [ "$missed" -lt 30 ] && kill -0 "$own" 2>/dev/null; do
    if [ -e pulse ]; then
        rm -f ./pulse
        alone || break
        missed=0
    fi
    usleep 500000
    missed=$((missed+1))
done
