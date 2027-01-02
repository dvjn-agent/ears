# Sourced by check.sh in mode "record": what the recording code does, one
# scenario after the other, the same for every version.
SILENCE=4
now() { date +%s.%N; }
calc() { python3 -c "print(round($1, 1))"; }
yes() { python3 -c "import sys; sys.exit(not ($1))"; }
conf() { # conf '{"key": value}' ['{"server key": value}']: change settings while ears is stopped
  stop; root cat $DATA/settings.json | python3 -c '
import json,sys
d=json.load(sys.stdin); d["settings"].update(json.loads(sys.argv[1])); d["settings"]["stt_servers"][1].update(json.loads(sys.argv[2])); print(json.dumps(d))' "$1" "${2:-{\}}" >"$OUT/conf.json"
  root sh -c "cat >$DATA/settings.json; chown -R $U $H/.local" <"$OUT/conf.json"; start; }
outputs() { pactl list short source-outputs 2>/dev/null | wc -l; }
recording() { [ "$(outputs)" -gt "$IDLE" ]; }
stt_up() { EARS_STT_HOST=0.0.0.0 EARS_STT_API_KEY=test-key-123 EARS_STT_MODEL=whisper-base.en XDG_DATA_HOME=$D/stt-data setsid "$D/stt/ears-stt" >>"$D/logs/stt.log" 2>&1 </dev/null &
  for _ in $(seq 60); do curl -fsS --max-time 2 localhost:13278/health >/dev/null 2>&1 && break; sleep 0.5; done
  curl -fsS --max-time 60 -H "Authorization: Bearer test-key-123" -F file=@"$D/speech.wav" -F model=whisper-base.en localhost:13278/v1/audio/transcriptions >/dev/null; }
stt() { pkill "-$1" -x ears-stt; }
log() { root cat $H/ears.log | wc -l; }

# take NAME FILE WANT hand|silence [SECONDS COMMAND...]: one dictation, and
# COMMAND that many seconds into the speech. Sets got, words, ended (when the
# recording ended, in seconds after the speech), took (from there to the text).
take() {
  local name=$1 file=$2 want=$3 how=$4 at=${5:-} n t0 tend tstop l best=0 b played; shift 4; [ $# = 0 ] || shift
  n=$(count); l=$(log); printf stale | xclip -i -selection clipboard; rm -f "$OUT/stopped"
  user $BIN toggle; for _ in $(seq 30); do recording && break; sleep 0.2; done
  recording || res FAIL "$name: recording starts"
  sleep 1
  ( while recording; do sleep 0.15; done; now >"$OUT/stopped" ) & local watch=$!
  paplay -d speech "$file" & played=$!
  [ -n "$at" ] && ( sleep "$at"; "$@" ) &
  if [ -n "${PREVIEW:-}" ]; then for p in $PREVIEW; do sleep "$p"; import -window root "$OUT/$mode-$name-live.png"
    b=$(python3 "$here/ui.py" run "$want" "$(python3 "$here/ui.py" text "$OUT/$mode-$name-live.png")"); [ "$b" -gt "$best" ] && best=$b; done; fi
  wait $played; tend=$(now)
  if [ "$how" = hand ]; then sleep 0.7; recording && user $BIN toggle; fi
  for _ in $(seq 200); do [ -s "$OUT/stopped" ] && break; sleep 0.15; done
  if [ ! -s "$OUT/stopped" ]; then ended=never; user $BIN toggle; sleep 1; tstop=$(now); kill $watch 2>/dev/null; else tstop=$(cat "$OUT/stopped"); ended=$(calc "$tstop - $tend"); fi
  for _ in $(seq "${WAITS:-180}"); do [ "$(count)" -gt "$n" ] && break; [ -n "${FAILS:-}" ] && seen $FAILS && break; sleep 0.5; done
  took=$(calc "$(now) - $tstop"); sleep 1; shot "$name-after"; got=""; [ "$(count)" -gt "$n" ] && got=$(last)
  words=$(python3 "$here/ui.py" score "$want" "$got"); copied=$(clip)
  echo "  $name: recording ended ${ended} s after the speech, text ${took} s later, $words%: \"$got\""
  root tail -n +$((l + 1)) $H/ears.log | sort | uniq -c | sed "s/^/    log: /" | cut -c1-220
  [ -z "${PREVIEW:-}" ] || { [ "$best" -ge 3 ] && res PASS "$name: live preview" || res FAIL "$name: live preview"; echo "    preview: $best of the spoken words in a row on screen"; }
}
heard() { yes "$words >= $2" && res PASS "$1: words heard" || res FAIL "$1: words heard ($words%, want $2)"; [ -n "$got" ] && [ "$copied" = "$got" ] && res PASS "$1: copied" || res FAIL "$1: copied: \"$copied\""; }
uncut() { [ "$ended" != never ] && yes "$ended >= 0" && res PASS "$1: not cut off" || res FAIL "$1: not cut off (ended $ended s after the speech)"; }
stops() { [ "$ended" != never ] && yes "$2 - 1 <= $ended <= $2 + 1.8" && res PASS "$1: stops after $2 s of silence" || res FAIL "$1: stops after $2 s of silence (ended $ended s after the speech)"; }
alive() { [ "$(pid)" = "$P" ] && res PASS "$1: ears keeps running" || res FAIL "$1: ears keeps running"; }

# Four LibriSpeech sentences, 33 s, and versions of them.
curl -fsSL --max-time 30 --retry 8 --retry-all-errors "https://datasets-server.huggingface.co/rows?dataset=hf-internal-testing%2Flibrispeech_asr_dummy&config=clean&split=validation&offset=0&length=4" -o "$D/rows4.json"
python3 -I - "$D" <<'PY'
import json,sys
d=sys.argv[1]; rows=[r["row"] for r in json.load(open(d+"/rows4.json"))["rows"]]
open(d+"/long.txt","w").write(" ".join(r["text"] for r in rows)); open(d+"/long.urls","w").write("\n".join(r["audio"][0]["src"] for r in rows)+"\n")
PY
i=0; : >"$D/list"; while read -r u; do i=$((i + 1)); curl -fsSL --max-time 30 --retry 8 --retry-all-errors "$u" -o "$D/part$i.in"; ffmpeg -nostdin -loglevel error -y -i "$D/part$i.in" -ar 16000 -ac 1 -af apad=pad_dur=0.4 "$D/part$i.wav"; echo "file part$i.wav" >>"$D/list"; done <"$D/long.urls"
ffmpeg -nostdin -loglevel error -y -f concat -i "$D/list" -c:a pcm_f32le "$D/long.wav"
LONG=$(cat "$D/long.txt")
level() { ffmpeg -nostdin -hide_banner -i "$1" -af volumedetect -f null - 2>&1 | grep -oP 'mean_volume: \K[-0-9.]+'; }
quiet() { ffmpeg -nostdin -loglevel error -y -i "$D/long.wav" -af "volume=$(calc "$1 - ($(level "$D/long.wav"))")dB" -c:a pcm_f32le "$2"; echo "  $2: $(level "$2") dB on average"; }
echo "  long.wav: $(level "$D/long.wav") dB, $(ffprobe -v error -show_entries format=duration -of csv=p=0 "$D/long.wav") s"; quiet -40 "$D/q40.wav"; quiet -46 "$D/q46.wav"
ffmpeg -nostdin -loglevel error -y -i "$D/part1.wav" -i "$D/part2.wav" -filter_complex "[0]apad=pad_dur=2.5[a];[a][1]concat=n=2:v=0:a=1" -c:a pcm_f32le "$D/pause.wav"
# A noisy room: -50 dB all along, and 12 s of it after the sentence.
ffmpeg -nostdin -loglevel error -y -i "$D/part1.wav" -f lavfi -i "anoisesrc=r=16000:c=pink:a=0.5:d=20" -filter_complex "[0]adelay=2000,apad=pad_dur=12[s];[1]volume=$(calc "-50 - ($(ffmpeg -nostdin -hide_banner -f lavfi -i anoisesrc=r=16000:c=pink:a=0.5:d=20 -af volumedetect -f null - 2>&1 | grep -oP 'mean_volume: \K[-0-9.]+'))")dB[n];[s][n]amix=inputs=2:duration=first:normalize=0" -c:a pcm_f32le "$D/noisy.wav"
NOISY_TAIL=12.4

driver >/dev/null 2>&1; baseline >/dev/null 2>&1
root install -d -o "$U" $DATA; root sh -c "cat >$DATA/settings.json; chown -R $U $H/.local" <"$here/settings.json"
IDLE=$(outputs); conf '{"history_limit": 100, "max_duration_secs": 120}'; P=$(pid); ok "starts" pid

echo "-- with a server"
PREVIEW="8 8 8" take server "$D/long.wav" "$LONG" hand; heard server 80
take server-silence "$D/long.wav" "$LONG" silence; heard server-silence 80; uncut server-silence; stops server-silence $SILENCE
take server-pause "$D/pause.wav" "$(head -c 10000 "$D/long.txt" | python3 -c 'import sys,json; print(" ".join(r["row"]["text"] for r in json.load(open(sys.argv[1]))["rows"][:2]))' "$D/rows4.json")" silence; heard server-pause 70; uncut "server-pause, 3 s in the middle"

echo "-- quiet speech and noise"
take quiet-40dB "$D/q40.wav" "$LONG" silence; uncut quiet-40dB; stops quiet-40dB $SILENCE; heard quiet-40dB 70
take quiet-46dB "$D/q46.wav" "$LONG" silence; uncut quiet-46dB; stops quiet-46dB $SILENCE; heard quiet-46dB 60
take noisy-room "$D/noisy.wav" "$WANT" silence; ended=$([ "$ended" = never ] && echo never || calc "$ended + $NOISY_TAIL"); stops noisy-room $SILENCE; heard noisy-room 70
n=$(count); user $BIN toggle; sleep 9; recording && res PASS "nothing said: keeps waiting" || res FAIL "nothing said: keeps waiting"; recording && user $BIN toggle; sleep 6; shot nothing
[ "$(count)" = "$n" ] && seen No speech detected && res PASS "nothing said: says so, no text" || res FAIL "nothing said: $(python3 "$here/ui.py" text "$OUT/$mode-nothing.png")"
conf '{"silence_stop_secs": 2}'; P=$(pid); take silence-2s "$D/speech.wav" "$WANT" silence; stops silence-2s 2; heard silence-2s 75
conf '{"silence_stop_secs": 4}' '{"kind": "openai"}'; P=$(pid)

echo "-- a server without streaming"
PREVIEW="12 9 9" take batch "$D/long.wav" "$LONG" hand; heard batch 80

echo "-- failures"
down() { # the server is down from the start
  stt KILL; sleep 1; n=$(count); FAILS="Transcription failed" take "$1" "$D/speech.wav" "$WANT" hand; sleep 1; import -window root "$OUT/$mode-$1.png"
  seen Transcription failed && res PASS "$1: error shown" || res FAIL "$1: error shown"; echo "    on screen: $(python3 "$here/ui.py" text "$OUT/$mode-$1.png" | tr -s ' \n' ' ')"
  [ "$(count)" = "$n" ] && res PASS "$1: nothing saved" || res FAIL "$1: nothing saved"; alive "$1"; stt_up
  take "$1-back" "$D/speech.wav" "$WANT" hand; heard "$1, then back" 75; }
lost() { # 18 s into the speech
  WAITS=200 take "$1" "$D/long.wav" "$LONG" hand 18 stt "$2"; heard "$1" 25; alive "$1"; [ "$2" = KILL ] && stt_up || stt CONT; sleep 2; }
down batch-down; lost batch-lost KILL; lost batch-hangs STOP
conf '{}' '{"kind": "ears"}'; P=$(pid)
down stream-down; lost stream-lost KILL; lost stream-hangs STOP
take after-failures "$D/speech.wav" "$WANT" hand; heard after-failures 75

echo "-- the microphone, and many in a row"
threads() { root sh -c "ls /proc/$(pid)/task | wc -l"; }; files() { root sh -c "ls /proc/$(pid)/fd | wc -l"; }; mem() { root sh -c "grep VmRSS /proc/$(pid)/status" | grep -o '[0-9]*'; }
replug() { pactl load-module module-remap-source master=speech.monitor source_name=testmic source_properties=device.description=Testmic >/dev/null; pactl set-default-source testmic; sleep 1; }
unplug() { pactl unload-module "$(pactl list short modules | grep source_name=testmic | cut -f1)"; }
n=$(count); user $BIN toggle; sleep 2; paplay -d speech "$D/long.wav" & sleep 14; unplug; sleep 3; [ "$(count)" = "$n" ] && user $BIN toggle; for _ in $(seq 60); do [ "$(count)" -gt "$n" ] && break; sleep 0.5; done; wait $!
got=""; [ "$(count)" -gt "$n" ] && got=$(last); words=$(python3 "$here/ui.py" score "$LONG" "$got"); sleep 1; copied=$(clip); shot unplugged; echo "  unplugged: $words%: \"$got\""; heard "microphone removed" 20; alive "microphone removed"
replug; IDLE=$(outputs); take replugged "$D/speech.wav" "$WANT" hand; heard replugged 75
t=$(threads) f=$(files) m=$(mem); n=$(count); bad=0
for i in 1 2 3 4 5 6; do take "row$i" "$D/speech.wav" "$WANT" hand; yes "$words >= 75" || bad=$((bad + 1)); done
[ "$bad" = 0 ] && [ "$(count)" = $((n + 6)) ] && res PASS "six in a row" || res FAIL "six in a row: $bad bad, $(($(count) - n)) saved"
echo "    before and after: threads $t $(threads), files $f $(files), memory $m $(mem) kB"; alive "six in a row"
for i in 1 2 3 4 5 6; do user $BIN toggle; sleep 0.3; done; sleep 8; recording && user $BIN toggle; sleep 4; recording && res FAIL "quick toggles: recording ends" || res PASS "quick toggles: recording ends"
take after-toggles "$D/speech.wav" "$WANT" hand; heard after-toggles 75

echo "-- typed"
conf '{"auto_type": true, "auto_copy": false}'; P=$(pid)
rm -f "$OUT/typed.txt"; xterm -geometry 38x10+0+0 -e sh -c "stty -icanon; cat >'$OUT/typed.txt'" & x=$!; sleep 2; xdotool mousemove 100 80 click 1; sleep 0.5
take typed "$D/speech.wav" "$WANT" hand; sleep 2; t=$(cat "$OUT/typed.txt"); [ -n "$got" ] && [ "$t" = "$got" ] && res PASS "typed: into the focused window" || res FAIL "typed: \"$t\" for \"$got\""
[ "$copied" = stale ] && res PASS "typed: clipboard untouched" || res FAIL "typed: clipboard untouched: $copied"; kill $x 2>/dev/null
conf '{"auto_type": false, "auto_copy": true}'

echo "-- on this device"
click Settings; click This device; for _ in $(seq 120); do root test -s $DATA/tinyasr-models/en-ru-uk.tzf -a -s $DATA/tinyasr-models/silero_vad.onnx && break; sleep 1; done; sleep 5; click Dictate; P=$(pid)
root grep -q '"stt_selected": "device"' $DATA/settings.json && res PASS "this device chosen" || res FAIL "this device chosen"
stt KILL # nothing may fall back to it
PREVIEW="8 8 8" take device "$D/long.wav" "$LONG" hand; heard device 75
take device-silence "$D/long.wav" "$LONG" silence; uncut device-silence; stops device-silence $SILENCE; heard device-silence 75
take device-quiet-40dB "$D/q40.wav" "$LONG" silence; uncut device-quiet-40dB; stops device-quiet-40dB $SILENCE; heard device-quiet-40dB 60
docker network disconnect bridge "$C"
take offline "$D/long.wav" "$LONG" hand; heard offline 75
stop; start; P=$(pid); PREVIEW="8 8 8" take offline-restarted "$D/long.wav" "$LONG" silence; heard offline-restarted 75; stops offline-restarted $SILENCE; alive offline
docker network connect bridge "$C"
p=$(root cat $H/ears.log | grep -c panicked); [ "$p" = 0 ] && res PASS "no panic in the log" || { res FAIL "$p panics in the log"; root grep -A3 panicked $H/ears.log | head -20; }
