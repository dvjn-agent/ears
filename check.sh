#!/usr/bin/env bash
# check.sh SYSTEM clean VERSION | SYSTEM upgrade FROM TO
# SYSTEM: IMAGE for deb/rpm/arch, or appimage=IMAGE. Results in $OUT.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
sys=$1 mode=$2 from=$3 to=${4:-$3}
D=${DESK:?} OUT=${OUT:?}; mkdir -p "$OUT"
export XDG_RUNTIME_DIR=$D/run DISPLAY=:99 DBUS_SESSION_BUS_ADDRESS=unix:path=$D/run/bus
img=${sys#appimage=}
case $sys in appimage=*) kind=appimage ;; fedora*) kind=rpm ;; arch*) kind=arch ;; *) kind=deb ;; esac
U=$(id -u) C=ears-check-$$ H=/home/tester DATA=/home/tester/.local/share/dev.dvjn.ears
BIN=ears; [ $kind = appimage ] && BIN=$H/ears.AppImage
R=$OUT/results.txt; WANT=$(cat "$D/speech.txt"); new_ver=$(printf '%s\n%s\n' 0.7.0 "$to" | sort -V | head -1)

res() { printf '%-5s %-9s %s\n' "$1" "$mode" "$2" | tee -a "$R"; }
ok() { local n=$1; shift; if "$@"; then res PASS "$n"; else res FAIL "$n"; fi; }
root() { docker exec -i -e DEBIAN_FRONTEND=noninteractive "$C" "$@"; }
EXTRA=()
envs=(-e HOME=$H -e DISPLAY=:99 -e XDG_RUNTIME_DIR=/run/user/$U -e DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$U/bus -e LANG=C.UTF-8 -e XDG_SESSION_TYPE=x11)
user() { docker exec -i -u "$U" -w $H "${envs[@]}" "$C" "$@"; }
shot() { import -window root "$OUT/$mode-$1.png" 2>/dev/null; }
pid() { docker exec -u "$U" "$C" sh -c 'for p in /proc/[0-9]*; do case "$(readlink $p/exe 2>/dev/null)" in */ears|*/ears\ *) echo ${p#/proc/}; exit;; esac; done; exit 1'; }
start() { docker exec -d -u "$U" -w $H "${envs[@]}" ${EXTRA[@]+"${EXTRA[@]}"} -e EARS_SHOW=1 -e RUST_BACKTRACE=1 "$C" sh -c "exec $BIN >>$H/ears.log 2>&1"; sleep "${1:-7}"; }
stop() { local p; p=$(pid) && root sh -c "kill $p"; sleep 2; }
count() { root cat $DATA/history.json 2>/dev/null | python3 -c 'import json,sys; print(len(json.load(sys.stdin)))' 2>/dev/null || echo 0; }
last() { root cat $DATA/history.json 2>/dev/null | python3 -c 'import json,sys; print(json.load(sys.stdin)[0])' 2>/dev/null; }
clip() { timeout 5 xclip -o -selection clipboard 2>/dev/null; }
click() { # click WORDS...: found by OCR
  local f=$OUT/$mode-ui.png xy; import -window root "$f"
  xy=$(python3 "$here/ui.py" find "$f" "$@") || { echo "  not on screen: $*"; return 1; }
  xdotool mousemove ${xy} sleep 0.2 click 1; sleep 1.5; }
seen() { import -window root "$OUT/$mode-ui.png"; python3 "$here/ui.py" find "$OUT/$mode-ui.png" "$@" >/dev/null; }

# dictate NAME [silence|toggle|tray|unplug]: play the clip into the microphone.
dictate() {
  local name=$1 how=${2:-toggle} n got score c item before
  n=$(count); printf stale | xclip -i -selection clipboard; before=$(wc -l < "$D/logs/sni.log")
  if [ "$how" = tray ]; then
    item=$(grep tray-item "$D/logs/sni.log" | tail -1 | cut -d' ' -f2)
    gdbus call --session --dest "$item" --object-path /StatusNotifierItem --method org.kde.StatusNotifierItem.Activate 0 0 >/dev/null
  else user $BIN toggle; fi
  sleep 2
  if [ "$how" = unplug ]; then
    paplay -d speech "$D/speech.wav" & sleep 4; shot "$name-during"
    pactl unload-module "$(pactl list short modules | grep source_name=testmic | cut -f1)"; wait $!; sleep 1
    user $BIN toggle
  else
    paplay -d speech "$D/speech.wav" & sleep 3; shot "$name-during"; wait $!; sleep 0.7
    [ "$how" = silence ] || user $BIN toggle
  fi
  for _ in $(seq 60); do [ "$(count)" -gt "$n" ] && break; sleep 1; done
  sleep 1.5; shot "$name-after"; got=$(last); c=$(clip)
  [ "$(count)" -gt "$n" ] || got=""
  score=$(python3 "$here/ui.py" score "$WANT" "$got")
  echo "  $name: \"$got\" ($score%)"
  [ "$score" -ge "${MIN:-75}" ] && res PASS "$name: text ($score% of the words)" || res FAIL "$name: text ($score%): \"$got\""
  [ -n "$got" ] && [ "$c" = "$got" ] && res PASS "$name: clipboard" || res FAIL "$name: clipboard: \"$c\""
  tail -n +$((before + 1)) "$D/logs/sni.log" | grep '^notify' | sed 's/^/  /'
}

fetch() { # the published file of version $1
  local v=$1 f
  case $kind in deb) f=ears_${v}_amd64.deb ;; rpm) f=ears-$v-1.x86_64.rpm ;; appimage) f=ears_${v}_amd64.AppImage ;; *) return ;; esac
  [ -s "$D/pkgs/$f" ] || curl -fsSL "https://github.com/dvjn/ears/releases/download/v$v/$f" -o "$D/pkgs/$f"
  docker cp -q "$D/pkgs/$f" "$C:/$f"; root chmod 755 "/$f"; pkg=/$f; }
install() {
  fetch "$1"
  case $kind in
    deb) root apt-get install -y --no-install-recommends "$pkg" ;;
    rpm) root dnf install -y --setopt=install_weak_deps=False "$pkg" ;;
    appimage) root install -o "$U" -m755 "$pkg" $H/ears.AppImage ;;
    arch) if [ -s "$D/pkgs/ears-$1-1-x86_64.pkg.tar.zst" ]; then
        docker cp -q "$D/pkgs/ears-$1-1-x86_64.pkg.tar.zst" "$C:/"; root bash -c "yes '' | pacman -U /ears-$1-1-x86_64.pkg.tar.zst"; return; fi
      # The README's commands. An older version is the same repository at that release.
      if [ "${repo_added:-}" = 1 ]; then
        root sed -i "s#^Server = https://github.com/dvjn/.*#Server = https://github.com/dvjn/ears/releases/latest/download#" /etc/pacman.conf
      else
        root bash -ec 'curl -fsSL https://raw.githubusercontent.com/dvjn/ears/main/packaging/ears.gpg | sudo pacman-key --add -
          sudo pacman-key --lsign-key 4DDA82BEE1876C012B370C206EE7D0F38E85F53D
          printf "\n[ears]\nServer = https://github.com/dvjn/ears/releases/latest/download\n" | sudo tee -a /etc/pacman.conf' || return 1
        [ "$mode" = upgrade ] && root sed -i "s#^Server = https://github.com/dvjn/.*#Server = https://github.com/dvjn/ears/releases/download/v$1#" /etc/pacman.conf
        repo_added=1
      fi
      root bash -c 'yes "" | sudo pacman -Syu ears' ;;
  esac; }
version() { case $kind in deb) root dpkg-query -W -f '${Version}' ears ;; rpm) root rpm -q --qf '%{VERSION}' ears ;;
  arch) root pacman -Q ears | sed 's/ears //;s/-1$//' ;; appimage) root sha256sum $H/ears.AppImage | cut -c1-12 ;; esac; }
want_version() { [ $kind = appimage ] && { sha256sum "$D/pkgs/ears_$1_amd64.AppImage" | cut -c1-12; return; }; echo "$1"; }
driver() { case $kind in deb|appimage) root apt-get install -y --no-install-recommends mesa-vulkan-drivers ;;
  rpm) root dnf install -y --setopt=install_weak_deps=False mesa-vulkan-drivers ;; esac; }

# What every desktop has and the package doesn't name; added once the strict
# start has been recorded.
baseline() {
  case $kind in
    deb|appimage) root apt-get install -y --no-install-recommends ca-certificates fonts-dejavu-core
      root sh -c "apt-cache show libasound2t64 >/dev/null 2>&1" && root apt-get install -y --no-install-recommends libasound2t64
      [ $kind = deb ] || { root apt-get install -y --no-install-recommends fuse3 libxcb1 libvulkan1 libwayland-client0; root apt-get install -y --no-install-recommends libasound2t64 || root apt-get install -y --no-install-recommends libasound2; } ;;
    rpm) root dnf install -y --setopt=install_weak_deps=False ca-certificates dejavu-sans-fonts ;;
    arch) root pacman -S --noconfirm --needed ca-certificates ttf-dejavu ;;
  esac; }
state() { # how a start went
  if pid >/dev/null; then echo "runs"; else echo "exits"; fi
  root cat $H/ears.log | grep -E -A1 'panicked|symbol|main window|rror while loading|FUSE|usermount' | grep -v '^--' | sort -u | cut -c1-260; }
fresh() { stop; root rm -rf $H/ears.log $H/.local; }

cleanup() { docker logs "$C" >/dev/null 2>&1; docker cp -q "$C:$H/ears.log" "$OUT/$mode-ears.log" 2>/dev/null; docker rm -f "$C" >/dev/null 2>&1
  pactl list short sources 2>/dev/null | grep -q testmic || pactl load-module module-remap-source master=speech.monitor source_name=testmic source_properties=device.description=Testmic >/dev/null; pactl set-default-source testmic 2>/dev/null; }
trap cleanup EXIT

echo "== $sys $mode $from $to"
fuse=(); [ $kind = appimage ] && fuse=(--device /dev/fuse --cap-add SYS_ADMIN)
docker run -d --init --name "$C" --ipc=host --security-opt apparmor=unconfined "${fuse[@]}" \
  -v /tmp/.X11-unix:/tmp/.X11-unix -v "$D/run:/run/user/$U" "$img" sleep infinity >/dev/null || exit 1
root useradd -m -u "$U" tester || exit 1
# PulseAudio clients send the cookie the server wrote for this user.
root install -d -o "$U" $H/.config $H/.config/pulse; docker cp -q "$D/cookie" "$C:$H/.config/pulse/cookie"; root chown "$U" $H/.config/pulse/cookie
case $kind in
  deb|appimage) root apt-get update -qq ;;
  arch) # As on an installed Arch: a key of its own, sudo, and a Vulkan driver (the software one).
    { root pacman-key --init; root pacman-key --populate archlinux; root pacman -Syu --noconfirm sudo vulkan-swrast; } >"$OUT/$mode-prep.log" 2>&1 ;;
esac
root sh -c '. /etc/os-release; echo "$PRETTY_NAME"' | tee -a "$R"

if [ $mode = clean ] && { [ $kind = deb ] || [ $kind = rpm ]; }; then # weak dependencies too, as users install it
  fetch "$from"; case $kind in deb) root apt-get install -s "$pkg" ;; rpm) root dnf install --assumeno "$pkg" ;; esac >"$OUT/$mode-default-install.txt" 2>/dev/null
  grep -qE '^(Inst| *)mesa-vulkan-drivers|^Inst mesa-vulkan-drivers' "$OUT/$mode-default-install.txt" && res INFO "a default install brings mesa-vulkan-drivers" || res INFO "a default install brings no Vulkan driver"
fi
install "$from" >"$OUT/$mode-install.log" 2>&1 && [ "$(version)" = "$(want_version "$from")" ] && res PASS "install $from" || { res FAIL "install $from"; tail -20 "$OUT/$mode-install.log"; exit 0; }
grep -iE 'warn|error|unsigned|not signed' "$OUT/$mode-install.log" | head -5 | sed 's/^/  /'

if [ $kind = appimage ]; then
  user sh -c "cd $H && ./ears.AppImage --appimage-extract >/dev/null 2>&1"
  exe=$(root sh -c "find $H/squashfs-root -type f -name ears -path '*bin*' | head -1")
  root find $H/squashfs-root -name '*.so*' | sed 's/.*root/  bundled/' >"$OUT/$mode-bundled.txt"
else exe=/usr/bin/ears; fi
libs() { missing=$(root ldd "$exe" | grep 'not found' | awk '{print $1}' | sort -u | tr '\n' ' '); [ -z "$missing" ] && res PASS "ldd finds every library${1:-}" || res "${2:-FAIL}" "ldd misses on a bare image: $missing"; }
if [ $kind = appimage ]; then libs "" INFO; else libs; fi

if [ $mode = clean ]; then
  says() { tail -n +$((n + 1)) "$D/logs/sni.log" | grep '^notify' | grep -q 'Vulkan' && res PASS "no driver: says so in a notification" || res FAIL "no driver: no window and no notification"; }
  # The AppImage declares nothing: give it a desktop's libraries.
  [ $kind = appimage ] && { baseline >"$OUT/$mode-baseline.log" 2>&1; libs " on a desktop"; }
  if [ $kind != arch ]; then
    n=$(wc -l < "$D/logs/sni.log"); start 6; res INFO "start, no Vulkan driver, nothing but dependencies: $(state | tr '\n' ';')"; shot strict-no-driver; says; fresh
    driver >"$OUT/$mode-driver.log" 2>&1
  fi
  via=lavapipe
  case "$img" in debian:12|ubuntu:22.04) # their lavapipe draws black, whatever ears does
    via=OpenGL; root apt-get install -y --no-install-recommends libegl1 libgl1-mesa-dri libgles2 libgbm1 >>"$OUT/$mode-driver.log" 2>&1
    root mv /usr/share/vulkan/icd.d /usr/share/vulkan/icd.off ;; esac
  start 6; res INFO "start, $via, nothing but dependencies: $(state | tr '\n' ';')"; shot strict
  pid >/dev/null && seen Dictate && res PASS "its dependencies are enough to start" || res FAIL "its dependencies are enough to start"; fresh
  # Fonts: only Roboto, which GPUI doesn't look for, and none at all.
  root sh -c 'mv /usr/share/fonts /usr/share/fonts.off 2>/dev/null; mkdir -p /usr/share/fonts'
  start 6; res INFO "start with no font: $(state | tr '\n' ';')"; fresh
  docker cp -q "$(find /usr/share/fonts -name Roboto-Regular.ttf | head -1)" "$C:/usr/share/fonts/Roboto-Regular.ttf"; root chmod 644 /usr/share/fonts/Roboto-Regular.ttf
  start 6; shot roboto; pid >/dev/null && seen Dictate && res PASS "only Roboto installed: starts and draws" || res FAIL "only Roboto installed: $(state | tr '\n' ';')"
  user $BIN toggle; sleep 2.5; shot roboto-overlay; user $BIN toggle; sleep 4; click Settings; shot roboto-settings; fresh
  root sh -c 'rm -r /usr/share/fonts; mv /usr/share/fonts.off /usr/share/fonts 2>/dev/null'
  [ $via = lavapipe ] || root mv /usr/share/vulkan/icd.off /usr/share/vulkan/icd.d
  baseline >"$OUT/$mode-baseline.log" 2>&1
  root mv /usr/share/vulkan/icd.d /usr/share/vulkan/icd.off
  n=$(wc -l < "$D/logs/sni.log"); start 6; res INFO "a desktop without a Vulkan driver or OpenGL: $(state | tr '\n' ';')"
  [ $kind = arch ] && says; fresh
  case $kind in deb|appimage) root apt-get install -y --no-install-recommends libegl1 libgl1-mesa-dri libgles2 libgbm1 ;; rpm) root dnf install -y --setopt=install_weak_deps=False mesa-libEGL mesa-dri-drivers mesa-libgbm ;; arch) root pacman -S --noconfirm --needed mesa libglvnd ;; esac >"$OUT/$mode-gl.log" 2>&1
  start 6; shot opengl; seen Dictate && d="window drawn" || d="window not drawn"; res INFO "a desktop with OpenGL but no Vulkan driver: $d; $(state | tr '\n' ';')"; fresh
  root mv /usr/share/vulkan/icd.off /usr/share/vulkan/icd.d
  if [ "$img" = ubuntu:22.04 ]; then # is a black window ears or the driver?
    root apt-get install -y --no-install-recommends vulkan-tools >/dev/null 2>&1
    docker exec -d -u "$U" "${envs[@]}" "$C" timeout 8 vkcube; sleep 5; shot vkcube; sleep 4; user vulkaninfo --summary >"$OUT/$mode-vulkaninfo.txt" 2>&1
  fi
  start; shot start; ok "starts on a desktop" pid
  if seen Dictate; then res PASS "main window is drawn"; else
    res FAIL "main window is drawn with lavapipe $(root sh -c 'dpkg-query -W -f "\${Version}" mesa-vulkan-drivers 2>/dev/null')"
    stop; root mv /usr/share/vulkan/icd.d /usr/share/vulkan/icd.off; start; shot start-opengl
    seen Dictate && res INFO "the rest runs on OpenGL, where the window is drawn" || res FAIL "main window is drawn with OpenGL"
  fi
  root sh -c "cat /proc/$(pid)/maps" | awk '/\.so/{print $6}' | sort -u >"$OUT/$mode-loaded.txt"
  p1=$(pid); user $BIN toggle; sleep 2.5; shot toggle; [ "$(pid)" = "$p1" ] && grep -q . <<<"$p1" && res PASS "toggle from a second process leaves one instance" || res FAIL "toggle: second instance"
  user $BIN toggle; sleep 4
  grep -q tray-item "$D/logs/sni.log" && res PASS "tray item registers" || res FAIL "tray item registers"

  # A server with a key, set in the file.
  stop; root install -d -o "$U" $DATA; root sh -c "cat >$DATA/settings.json; chown -R $U $H/.local" <"$here/settings.json"
  start; shot server; dictate server toggle; dictate server-silence silence; dictate server-tray tray
  pactl set-default-source quietmic; dictate server-chosen-mic toggle; pactl set-default-source testmic

  # No CA certificates: the http server still works, https says why not.
  stop; root cp $DATA/settings.json /settings.bak; EXTRA=(-e SSL_CERT_FILE=/dev/null -e SSL_CERT_DIR=/nonexistent)
  start; dictate "no-certificates, http server" toggle; stop
  root sh -c "sed -i 's#http://172.17.0.1:13278/v1#https://api.openai.com/v1#; s#\"kind\": \"ears\"#\"kind\": null#' $DATA/settings.json"
  start; click Settings; shot nocerts-https; seen install ca && res PASS "no-certificates, https server: says what to install" || res FAIL "no-certificates, https server: $(root grep -cE panicked $H/ears.log) panics in the log"
  stop; EXTRA=(); root cp /settings.bak $DATA/settings.json; root chown "$U" $DATA/settings.json; start

  if [ "$(printf "%s\n" 0.7.0 "$new_ver" | sort -V | head -1)" = 0.7.0 ]; then
    click Settings; shot settings
    click This device && res PASS "This device chosen in Settings" || res FAIL "This device chosen in Settings"
    sleep 1; shot device-downloading
    for _ in $(seq 120); do root test -s $DATA/tinyasr-models/en-ru-uk.tzf -a -s $DATA/tinyasr-models/silero_vad.onnx && break; sleep 1; done; sleep 5; shot device-ready
    root ls -l $DATA/tinyasr-models | sed 's/^/  /'
    root grep -q '"stt_selected": "device"' $DATA/settings.json && res PASS "the choice is saved" || res FAIL "the choice is saved"
    click Dictate; dictate device toggle; dictate device-silence silence
    docker network disconnect bridge "$C"
    root sh -c 'timeout 5 bash -c "exec 3<>/dev/tcp/1.1.1.1/443"' 2>/dev/null && res FAIL "network is off" || res INFO "network is off"
    dictate offline toggle
    stop; start; shot offline-restart; dictate offline-restarted silence
    docker network connect bridge "$C"
  fi
  MIN=15 dictate unplug unplug; ok "still running after the microphone was unplugged" pid
  root grep -iE 'panic|error|fail' $H/ears.log | sort | uniq -c | head -10 | sed 's/^/  log: /'

  if [ $kind != appimage ]; then
    case $kind in deb) root apt-get install -y --no-install-recommends systemd ;; rpm) root dnf install -y systemd ;; esac >/dev/null 2>&1
    v=$(user systemd-analyze --user verify /usr/lib/systemd/user/ears.service 2>&1); [ $? = 0 ] && ! grep -q ears <<<"$v" && res PASS "systemd unit is valid" || res FAIL "systemd unit: $v"
    ok "unit can be enabled" root systemctl --global enable ears
    root systemctl --global disable ears 2>/dev/null
    stop
    case $kind in deb) root apt-get purge -y ears ;; rpm) root dnf remove -y ears ;; arch) root pacman -Rns --noconfirm ears ;; esac >"$OUT/$mode-remove.log" 2>&1 && res PASS "uninstall" || res FAIL "uninstall"
    left=$(root find / -xdev \( -path /proc -o -path /sys -o -path /home -o -path "/ears*" -o -path /var/cache -o -path /var/lib/pacman/sync -o -path /var/log \) -prune -o \( -name 'ears' -o -name 'ears.*' -o -name 'ears-*' -o -name 'ears_*' \) -print)
    [ -z "$left" ] && res PASS "uninstall leaves nothing outside the user's data" || res FAIL "left behind: $left"
    ok "user data stays" root test -s $DATA/settings.json
  else stop; fi
elif [ $mode = record ]; then . "$here/record.sh"
else
  driver >/dev/null 2>&1; baseline >/dev/null 2>&1
  root install -d -o "$U" $DATA; root sh -c "cat >$DATA/settings.json; echo '[\"second note\",\"first note\"]' >$DATA/history.json; chown -R $U $H/.local" <"$here/settings.json"
  start; shot before; dictate "before ($from)"
  root cat $DATA/settings.json >"$OUT/$mode-settings-before.json"; root cat $DATA/history.json >"$OUT/$mode-history-before.json"
  p1=$(pid)
  install "$to" >"$OUT/$mode-install2.log" 2>&1 && [ "$(version)" = "$(want_version "$to")" ] && res PASS "upgrade to $to" || { res FAIL "upgrade to $to: $(version)"; tail -20 "$OUT/$mode-install2.log"; }
  [ "$(pid)" = "$p1" ] && res INFO "the running instance survives the upgrade, still the old version" || res INFO "the running instance is gone after the upgrade"
  stop; start; shot after; ok "starts after the upgrade" pid
  root cat $DATA/settings.json >"$OUT/$mode-settings-after.json"; root cat $DATA/history.json >"$OUT/$mode-history-after.json"
  ok "settings kept (server, key, prompt, everything)" python3 -c 'import json,sys; a,b=(json.load(open(f))["settings"] for f in sys.argv[1:]); d=[k for k in a if a[k]!=b.get(k)]; print("  changed:",d) if d else None; sys.exit(bool(d))' "$OUT/$mode-settings-before.json" "$OUT/$mode-settings-after.json"
  ok "history kept" cmp "$OUT/$mode-history-before.json" "$OUT/$mode-history-after.json"
  dictate "after ($to) with the kept server and key"
  click History; shot history; exists=$(root cat $H/ears.log | grep -c panicked); [ "$exists" = 0 ] && res PASS "no panic in the log" || res FAIL "$exists panics in the log"
fi
