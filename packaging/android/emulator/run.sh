#!/usr/bin/env bash
# Drives the app on the emulator that the workflow started: installs the APK, follows the steps
# of a profile (packaging/android/emulator/<profile>.steps) and leaves screenshots, the log and
# a summary in shots/. Fails when the app is not running at the end.
#
# Steps, one per line (positions are fractions of the screen, so they hold at any size):
#   shot NAME · tap X Y · swipe X1 Y1 X2 Y2 · text WORDS… · key CODE · sleep SECONDS
#   rotate 0|1 (portrait/landscape) · back
set -u
profile="${1:?profile}"
pkg=io.github.helionacon.jeralab
out="shots/$profile"
mkdir -p "$out"
steps="packaging/android/emulator/$profile.steps"

apk=$(ls dist/*x86_64.apk | head -1)
adb install -r "$apk" || exit 1
# The scripts folder is Documents/JeraLab, which needs the all-files access.
adb shell appops set --uid "$pkg" MANAGE_EXTERNAL_STORAGE allow
adb shell settings put system accelerometer_rotation 0
adb logcat -c
adb shell monkey -p "$pkg" -c android.intent.category.LAUNCHER 1 >/dev/null
sleep 25

rot=0
size() { # width height, as the screen is turned now
  local s
  s=$(adb shell wm size | tail -1 | grep -oE '[0-9]+x[0-9]+')
  local w=${s%x*} h=${s#*x}
  local natural_landscape=0
  [ "$w" -gt "$h" ] && natural_landscape=1
  if [ "$rot" != "$natural_landscape" ]; then echo "$h $w"; else echo "$w $h"; fi
}
px() { awk -v f="$1" -v n="$2" 'BEGIN { printf "%d", f * n }'; }
n=0
while read -r cmd a b c d rest; do
  case "$cmd" in
    '' | '#'*) continue ;;
    shot)
      n=$((n + 1))
      adb exec-out screencap -p > "$out/$(printf '%02d' "$n")-$a.png"
      ;;
    tap)
      read -r w h < <(size)
      adb shell input tap "$(px "$a" "$w")" "$(px "$b" "$h")"
      sleep 1
      ;;
    swipe)
      read -r w h < <(size)
      adb shell input swipe "$(px "$a" "$w")" "$(px "$b" "$h")" "$(px "$c" "$w")" "$(px "$d" "$h")" 600
      sleep 1
      ;;
    text)
      # `input text` takes %s for a space and nothing else special once quoted for the shell.
      t="$a${b:+ $b}${c:+ $c}${d:+ $d}${rest:+ $rest}"
      adb shell input text "'$(printf '%s' "$t" | sed 's/ /%s/g')'"
      sleep 1
      ;;
    key) adb shell input keyevent "$a"; sleep 1 ;;
    back) adb shell input keyevent 4; sleep 1 ;;
    sleep) sleep "$a" ;;
    rotate)
      rot="$a"
      read -r w h < <(rot=0 size)
      # user_rotation counts quarter turns from the natural position of the device.
      if [ "$w" -gt "$h" ]; then turn=$((1 - a)); else turn="$a"; fi
      adb shell settings put system user_rotation "$turn"
      sleep 4
      ;;
    *) echo "unknown step: $cmd" >&2 ;;
  esac
done < "$steps"

{
  echo "profile: $profile"
  adb shell wm size | tail -1
  adb shell wm density | tail -1
  echo "android: $(adb shell getprop ro.build.version.release)"
  echo "keyboard: $(adb shell settings get secure default_input_method)"
  if adb shell pidof "$pkg" >/dev/null; then echo "app: running"; else echo "app: NOT RUNNING"; fi
  echo "documents:"
  adb shell ls -la /sdcard/Documents/JeraLab 2>&1 | head -20
} > "$out/summary.txt"
adb logcat -d -v brief | grep -iE "jeralab|RustStdoutStderr|panicked|FATAL|AndroidRuntime|DEBUG   " | tail -300 > "$out/log.txt"
cat "$out/summary.txt"
adb shell pidof "$pkg" >/dev/null
