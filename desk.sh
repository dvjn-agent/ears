#!/usr/bin/env bash
# The desktop around the system under test: X server, window manager, session
# bus with a tray watcher and a notification log, PulseAudio with a fake
# microphone, and a published ears-stt as the custom server. Runs on the host,
# so the container holds only the package and what it pulls in.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
D=${DESK:?}; mkdir -p "$D"/{run,logs,pkgs,stt}; chmod 700 "$D/run"
export XDG_RUNTIME_DIR=$D/run DISPLAY=:99 DBUS_SESSION_BUS_ADDRESS=unix:path=$D/run/bus
bg() { local log=$1; shift; setsid "$@" >"$D/logs/$log.log" 2>&1 < /dev/null & }

bg xvfb Xvfb :99 -screen 0 1000x760x24 -ac -nolisten tcp
bg dbus dbus-daemon --session --nofork --nopidfile --address="$DBUS_SESSION_BUS_ADDRESS"
sleep 2
bg openbox openbox
bg sni python3 -u "$here/sni.py"
head -c 256 /dev/urandom >"$D/cookie"; install -Dm600 "$D/cookie" ~/.config/pulse/cookie
if [ "${AUDIO:-pulseaudio}" = pipewire ]; then # what current desktops run
  bg pipewire pipewire; sleep 1; bg wireplumber wireplumber; bg pulse pipewire-pulse
else bg pulse pulseaudio --daemonize=no --exit-idle-time=-1 -n -L "module-native-protocol-unix auth-anonymous=1"; fi
sleep 4; pactl info | grep 'Server Name'
for name in speech quiet; do pactl load-module module-null-sink sink_name=$name; done; sleep 1
pactl load-module module-remap-source master=speech.monitor source_name=testmic source_properties=device.description=Testmic
pactl load-module module-remap-source master=quiet.monitor source_name=quietmic source_properties=device.description=Quietmic
sleep 2
pactl set-default-source testmic; pactl set-default-sink speech
pactl list short sources

# A real microphone is never digital silence, which ears takes for a dead one.
ffmpeg -loglevel error -y -f lavfi -i anoisesrc=r=16000:a=0.0008:d=2400 -ac 1 "$D/noise.wav"
bg noise paplay -d speech "$D/noise.wav"; bg noise2 paplay -d quiet "$D/noise.wav"

# A LibriSpeech clip and its transcript.
curl -fsSL --max-time 30 --retry 8 --retry-all-errors "https://datasets-server.huggingface.co/rows?dataset=hf-internal-testing%2Flibrispeech_asr_dummy&config=clean&split=validation&offset=0&length=1" -o "$D/rows.json"
python3 -I - "$D" <<'PY'
import json,sys
d=sys.argv[1]; r=json.load(open(d+"/rows.json"))["rows"][0]["row"]
open(d+"/speech.txt","w").write(r["text"])
open(d+"/speech.url","w").write(r["audio"][0]["src"])
PY
curl -fsSL --max-time 30 --retry 8 --retry-all-errors "$(cat "$D/speech.url")" -o "$D/speech.in"
ffmpeg -loglevel error -y -i "$D/speech.in" -ar 16000 -ac 1 "$D/speech.wav"
cat "$D/speech.txt"; ffprobe -v error -show_entries format=duration "$D/speech.wav"

# The custom server, with a key, reachable from containers.
curl -fsSL --max-time 120 --retry 5 --retry-all-errors "https://github.com/dvjn/ears/releases/download/v$STT_VERSION/ears-stt-$STT_VERSION-x86_64.tar.gz" | tar xz -C "$D/stt" --strip-components=1
EARS_STT_HOST=0.0.0.0 EARS_STT_API_KEY=test-key-123 EARS_STT_MODEL=whisper-base.en XDG_DATA_HOME=$D/stt-data \
  bg stt "$D/stt/ears-stt"
for _ in $(seq 90); do curl -fsS --max-time 5 localhost:13278/health 2>/dev/null && break; sleep 1; done; echo
curl -fsS --max-time 60 -H "Authorization: Bearer test-key-123" -F file=@"$D/speech.wav" -F model=whisper-base.en localhost:13278/v1/audio/transcriptions; echo
