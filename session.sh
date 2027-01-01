#!/usr/bin/env bash
# The README's `systemctl --user enable --now ears` in a real user manager.
set -uo pipefail
D=$DESK; R=$OUT/results.txt
res() { printf '%-5s session   %s\n' "$1" "$2" | tee -a "$R"; }
v=$(curl -fsSL "https://github.com/dvjn/ears/releases/download/v$TO/ears_${TO}_amd64.deb" -o /tmp/ears.deb && sudo apt-get install -y /tmp/ears.deb 2>&1); echo "$v" | tail -5
ldd /usr/bin/ears | grep -i asound; dpkg -l | grep -i asound
sudo loginctl enable-linger "$USER"; export XDG_RUNTIME_DIR=/run/user/$(id -u); sleep 3
unset DBUS_SESSION_BUS_ADDRESS
systemctl --user set-environment DISPLAY=:99 DBUS_SESSION_BUS_ADDRESS=unix:path=$D/run/bus PULSE_SERVER=unix:$D/run/pulse/native EARS_SHOW=1
state() { systemctl --user is-active ears; }
systemctl --user enable --now ears 2>&1 | sed 's/^/  /'; sleep 2
res INFO "enable --now with no graphical-session.target (a compositor started without systemd): $(state)"
systemctl --user disable ears 2>/dev/null
mkdir -p ~/.config/systemd/user
printf '[Unit]\nDescription=a desktop session\nBindsTo=graphical-session.target\nBefore=graphical-session.target\n' > ~/.config/systemd/user/desk-session.target
systemctl --user daemon-reload; systemctl --user start desk-session.target
systemctl --user enable --now ears 2>&1 | sed 's/^/  /'; sleep 6
[ "$(state)" = active ] && res PASS "enable --now in a session" || res FAIL "enable --now in a session: $(state)"
DISPLAY=:99 import -window root "$OUT/session.png"
p=$(systemctl --user show -p MainPID --value ears); ears toggle; sleep 2; [ "$(pgrep -xc ears)" = 1 ] && res PASS "ears toggle reaches the unit's instance" || res FAIL "ears toggle: $(pgrep -xa ears)"
ears toggle; sleep 3
kill -9 "$p"; sleep 6; [ "$(state)" = active ] && res PASS "restarts after a crash" || res FAIL "restarts after a crash: $(state)"
systemctl --user stop desk-session.target; sleep 3
res INFO "session target stopped: graphical-session.target is $(systemctl --user is-active graphical-session.target), ears is $(state)"
systemctl --user stop ears; sleep 2; res INFO "ears stopped by hand: graphical-session.target is $(systemctl --user is-active graphical-session.target)"
systemctl --user start desk-session.target; sleep 4; systemctl --user stop desk-session.target graphical-session.target; sleep 3; [ "$(state)" != active ] && res PASS "stops with the session" || res FAIL "stops with the session"
systemctl --user start desk-session.target; sleep 5; [ "$(state)" = active ] && res PASS "starts with the session (login)" || res FAIL "starts with the session: $(state)"
systemctl --user set-environment DISPLAY=:77; systemctl --user reset-failed ears; systemctl --user restart ears; sleep 25
res INFO "display not up yet: $(state), $(systemctl --user show -p NRestarts --value ears) restarts"
journalctl --user -u ears --no-pager > "$OUT/journal.log" 2>&1 || sudo journalctl _SYSTEMD_USER_UNIT=ears.service --no-pager > "$OUT/journal.log"
systemctl --user disable --now ears; sudo apt-get purge -y ears >/dev/null 2>&1 && res PASS "purge"
