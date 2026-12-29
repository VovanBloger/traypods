# One connection request. Runs in memory on the previously verified Mini 2.
# Never make the speaker discoverable, change pairing or disconnect a phone.
export LC_ALL=C
done_with() { printf '%s\n' "$1"; exit 0; }
[ "$(cat /sys/class/net/wlan0/address)" = "$1" ] || done_with identity
path=/org/bluez/hci0
device="$path/dev_$2"
peer=$(printf '%s' "$2" | tr _ :)
# These properties are all booleans. Avoid a further D-Bus introspection
# request on every read. Keep gdbus for older firmware and unknown replies.
read_boolean() {
    value=$(dbus-send --system --print-reply=literal --reply-timeout=2000 --dest=org.bluez "$1" org.freedesktop.DBus.Properties.Get "string:$2" "string:$3" 2>/dev/null) || return 1
    set -f
    set -- $value
    [ "$#" = 3 ] && [ "$1" = variant ] && [ "$2" = boolean ] || return 1
    case "$3" in
        true|false) printf '(<%s>,)\n' "$3" ;;
        *) return 1 ;;
    esac
}
get_prop() {
    read_boolean "$@" || gdbus call --system --timeout 2 -d org.bluez -o "$1" -m org.freedesktop.DBus.Properties.Get "$2" "$3" 2>/dev/null
}
adapter() { get_prop "$path" org.bluez.Adapter1 "$1"; }
client() { get_prop "$device" org.bluez.Device1 "$1"; }
set_adapter() { gdbus call --system --timeout 3 -d org.bluez -o "$path" -m org.freedesktop.DBus.Properties.Set org.bluez.Adapter1 "$1" "$2" >/dev/null 2>&1; }
check_peer() {
    [ "$(client Paired)" = '(<true>,)' ] || done_with unpaired
    [ "$(client Blocked)" = '(<false>,)' ] || done_with blocked
}
check_others() {
    list=$(bluetoothctl devices Connected 2>/dev/null) || done_with unavailable
    if printf '%s\n' "$list" | grep -v "^Device $peer " | grep -q '[^[:space:]]'; then done_with busy; fi
}
request_profile() {
    gdbus call --system --timeout 5 -d org.bluez -o "$device" -m org.bluez.Device1.ConnectProfile 0000110a-0000-1000-8000-00805f9b34fb >/dev/null 2>&1 && done_with requested
    done_with pending
}
case "$3" in
    prepare|start)
        case "$(adapter Powered)" in
            '(<true>,)') ;;
            '(<false>,)')
                check_peer
                visible=$(adapter Discoverable)
                set_adapter Powered '<true>' || done_with power
                [ "$(adapter Powered)" = '(<true>,)' ] || done_with power
                if [ "$visible" = '(<false>,)' ] && [ "$(adapter Discoverable)" = '(<true>,)' ]; then
                    set_adapter Discoverable '<false>' || done_with visibility
                fi
                ;;
            *) done_with unavailable ;;
        esac
        check_peer
        check_others
        if [ "$(client Connected)" = '(<true>,)' ]; then done_with connected; fi
        if [ "$3" = start ]; then request_profile; fi
        done_with ready
        ;;
    connect)
        check_peer
        check_others
        request_profile
        ;;
    *) done_with invalid ;;
esac
