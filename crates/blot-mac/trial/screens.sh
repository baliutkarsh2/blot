#!/bin/bash
# Gives a spare Mac a second screen in a few places, carries him over with the real
# pointer, feeds him there and unplugs it while he is on it.
#
#   screens.sh BlotTest.app out
set -uo pipefail
app=$1; mkdir -p "$2"; out=$(cd "$2" && pwd); here=$(cd "$(dirname "$0")" && pwd)
exec > >(tee "$out/report.txt") 2>&1
tools=$(mktemp -d); hands=$tools/hands; play=$tools/play; mkdir -p "$play"
swiftc -O -suppress-warnings "$here/hands.swift" -o "$hands"
clang -fobjc-arc -framework Cocoa "$here/second.m" -o "$tools/second" || exit 1
fails=0
ask() { perl -e 'alarm 8; exec @ARGV' osascript "$@"; }
ok() { if eval "$2"; then echo "ok, $1"; else fails=$((fails + 1)); echo "FAIL $1, he is at $x $y"; tail -1 "$play/log.txt"; shot "fail-$fails"; fi; }
shot() { screencapture -x "$out/$name-$1.png" "$out/$name-$1-second.png"; }
# Being there is not enough, there has to be ink on that screen as well.
# In the middle of a jump he is above the place where the ink is counted.
seen() {
    local n; for n in 1 2 3; do
        still; shot "$1"; ink=$("$hands" inked "$out/$name-$1-second.png" $((x - left)) $((y - top)) "$w")
        [ "${ink:-0}" -gt 150 ] && break; echo "$ink points of ink at first, $(tail -1 "$play/log.txt" | cut -c1-70)"; sleep 1.5
    done
    ok "and he can be seen, $1, $ink points of ink" '[ "${ink:-0}" -gt 150 ]'
}
say() { printf '%s\n' "$1" > "$play/o"; mv "$play/o" "$play/orders.txt"; sleep "${2:-.6}"; }
at() { read -r _ x y _ <<< "$(grep '^now' "$play/log.txt" | tail -1)"; }
near() { [ $(($1 - $2)) -lt 4 ] && [ $(($2 - $1)) -lt 4 ]; }
# He may be out for a walk, and then he is gone before the hand is there.
still() { local n was; for n in $(seq 40); do at; was=$x,$y; sleep .7; at; [ "$x,$y" = "$was" ] && return; near "$x" "${was%,*}" && near "$y" "${was#*,}" && return; done; echo "he never stands still"; }
on() { at; [ "$x" -ge "$1" ] && [ "$x" -le $(($1 + $3)) ] && [ "$y" -ge "$2" ] && [ "$y" -le $(($2 + $4)) ]; }
carry() {
    local n from; for n in 1 2 3; do
        still; from=$(($(wc -l < "$play/log.txt"))); "$hands" move "$x" "$y"; sleep .3; "$hands" down "$x" "$y"; sleep .25; "$hands" drag "$1" "$2" 1.2; sleep .3
        [ "${3:-}" ] && shot "$3"; "$hands" up "$1" "$2"
        tail -n +"$from" "$play/log.txt" | grep -q "act Held" && return
        fails=$((fails + 1)); echo "FAIL the hand reached for him at $x $y and missed"; tail -n +"$from" "$play/log.txt" | cut -c1-90
    done
}

name=before
ask -e 'tell application "System Events" to tell every desktop to set picture to "/System/Library/Desktop Pictures/Solid Colors/Silver.png"'
printf 'met on\nsound on\nshape blot\n' > "$play/settings.txt"
open -n --env BLOT_HOME="$play" "$app"; sleep 9; at; "$hands" screens; echo "he is at $x $y"; shot start

while read -r -u 3 name w h sharp left top; do
    echo; echo "== $name, $w by $h, sharp $sharp, at $left $top (${SECONDS}s)"
    "$tools/second" "$w" "$h" "$sharp" "$left" "$top" & screen=$!
    sleep 6; "$hands" screens
    ask -e 'tell application "System Events" to tell every desktop to set picture to "/System/Library/Desktop Pictures/Solid Colors/Silver.png"'
    read -r left top w h <<< "$("$hands" second)"; echo "it is really at $left $top, $w by $h"
    midx=$((left + w / 2)) midy=$((top + h / 2)) low=$((top + h - 160))
    carry $midx $midy held; sleep 3
    ok "he lands on the second screen" "on $left $low $w 160"; seen landed

    [ "$name" = left ] && carry $((left + w - 30)) $midy || carry $((left + 30)) $midy; sleep 3
    ok "he can stand right next to the other screen" "on $left $low $w 160"; seen beside
    carry $midx $((top + h - 60)); sleep 3
    ok "and he is not dropped below it" "on $left $low $w 160"; seen low

    letter="$tools/$name.txt"; echo "hello $name" > "$letter"
    "$hands" source "$letter" $((left + 80)) $((top + 120)) 260 200 > "$out/$name-source.txt" & files=$!
    sleep 2; still
    "$hands" throw $((left + 200)) $((top + 230)) "$x" "$y" .7 .3; sleep 2.5; shot fed
    ok "he eats there" '[ ! -e "$letter" ]'
    kill $files; sleep .5
    echo "his words are at $("$hands" windows BlotTest | awk '{print $3, $4, $5, $6}' | tr '\n' ';')"
    still; "$hands" click "$x" "$y"; sleep 2.5; ok "a click on his belly brings it back" '[ "$(cat "$letter" 2>/dev/null)" = "hello $name" ]'

    "$hands" window $((left + 200)) $((top + h - 420)) 480 300 Notes > /dev/null 2>&1 & notes=$!
    sleep 2; carry $((left + 420)) $((top + h - 560)); sleep 3
    ok "he stands on a window there" "on $((left + 190)) $((top + h - 540)) 500 160"; seen window
    kill $notes; sleep 3; ok "and falls when it closes" "on $left $low $w 160"

    still; "$hands" right "$x" "$y"; sleep 1.2; shot menu
    ask -e 'tell application "System Events" to keystroke "turn into"' -e 'delay .4' -e 'tell application "System Events" to key code 36'; sleep 2.5
    say "chooser tell" .8; grep '^chooser' "$play/log.txt" | tail -1; shot chooser
    ok "the window with everyone opens" '[[ $(grep "^chooser" "$play/log.txt" | tail -1) == "chooser page"* ]]'
    "$hands" windows BlotTest | awk '$5 > 400 { print "that window is at", $3, $4, "and", $5, "by", $6 }'
    ask -e 'tell application "System Events" to key code 53'; sleep 1

    on "$left" "$top" "$w" "$h" || { echo "he walked off, so he is carried back"; carry $midx $midy; sleep 3; }
    kill $screen; wait $screen 2>/dev/null; sleep 5; "$hands" screens
    ok "unplugged, and he is back on the first" "on 0 0 $("$hands" screens | sed -E 's/^\(0.0, 0.0, ([0-9]+)\.0, ([0-9]+)\.0\).*/\1 \2/' | head -1)"; shot unplugged
    ok "he still runs" 'pgrep -x BlotTest > /dev/null'
done 3<<'END'
right 1920 1080 1 1024 0
left 1440 900 2 -1440 -100
above 1600 900 1 -200 -900
END
name=asleep; echo; echo "== asleep for 75 seconds"
# A Mac that sleeps stops everything and goes on later as if nothing had happened.
pid=$(pgrep -x BlotTest); kill -STOP "$pid"; sleep 75; kill -CONT "$pid"; sleep 3
lines=$(wc -l < "$play/log.txt"); before=$(ps -o time= -p "$pid"); sleep 10; echo "processor time $before to $(ps -o time= -p "$pid") in the 10 s after"
ok "he runs again" '[ $(($(wc -l < "$play/log.txt") - lines)) -gt 20 ]'
letter="$tools/asleep.txt"; echo "hello asleep" > "$letter"
"$hands" source "$letter" 80 120 260 200 > /dev/null & files=$!
sleep 2; still; "$hands" throw 200 230 "$x" "$y" .7 .3; sleep 2.5; ok "he still eats" '[ ! -e "$letter" ]'; kill $files; sleep .5
still; "$hands" click "$x" "$y"; sleep 2.5; ok "and gives it back" '[ "$(cat "$letter" 2>/dev/null)" = "hello asleep" ]'

"$hands" screens; ls ~/Library/Logs/DiagnosticReports 2>/dev/null | grep -i blot || echo "no crash"
cp "$play/log.txt" "$out/log.txt"; echo "screens.sh, $fails failed"
ask -e 'tell application "BlotTest" to quit' || pkill -x BlotTest
