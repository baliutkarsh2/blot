#!/bin/bash
# A normal Mac can forbid an app to take anything out of the Trash. The Macs that
# GitHub lends do not, so the test app pretends. Every meal has to come back anyway.
#
#   guard.sh BlotTest.app hands out
set -uo pipefail
app=$1 hands=$2 out=$3 fails=0
play=$(mktemp -d)/play box="$HOME/Guarded"; mkdir -p "$play" "$box"
ask() { perl -e 'alarm 8; exec @ARGV' osascript "$@" 2>&1; }
shot() { screencapture -x "$out/$1.png" || echo "no picture of $1"; }
say() { printf '%s\n' "$1" > "$play/o"; mv "$play/o" "$play/orders.txt"; sleep "${2:-.6}"; }
ok() { if eval "$2"; then echo "ok, $1"; else fails=$((fails + 1)); echo "FAIL $1"; tail -1 "$play/log.txt"; shot "25-fail-$fails"; fi; }
held() { ls "$play/Belly" 2>/dev/null | wc -l | tr -d ' '; }
click() { say "near 0 6"; say press .1; say release 3; say real; }

open -n --env BLOT_HOME="$play" --env BLOT_GUARD=1 "$app"
for _ in $(seq 60); do grep -q 'act Rest' "$play/log.txt" 2>/dev/null && break; sleep .25; done

echo "dear you" > "$box/letter.txt"; mkdir -p "$box/album/deep"; echo one > "$box/album/deep/one.txt"
say "drop 0 0 $box/letter.txt" 6
ok "the letter is eaten and one copy waits in his belly" '[ ! -e "$box/letter.txt" ] && [ "$(held)" = 1 ]'
click; ok "a click on his belly brings it back" '[ "$(cat "$box/letter.txt" 2>/dev/null)" = "dear you" ]'
ok "nothing stays in his belly" '[ "$(held)" = 0 ]'
say "drop 0 0 $box/album" 2; say "drop 0 0 $box/album" 6
ok "a whole folder is eaten" '[ ! -e "$box/album" ]'
click; ok "and comes back too" '[ "$(cat "$box/album/deep/one.txt" 2>/dev/null)" = one ]'

echo "older" > "$box/older.txt"; say "drop 0 0 $box/older.txt" 68
ok "after a minute the copy is gone" '[ ! -e "$box/older.txt" ] && [ "$(held)" = 0 ]'
say menu; say "pick 100" 5; shot 24-may-he-ask-finder
if [ ! -e "$box/older.txt" ]; then
    echo busy > "$box/busy.txt"; say "drop 0 0 $box/busy.txt" 2; shot 24-one-sec
    ok "he eats nothing while Finder is asking" '[ -e "$box/busy.txt" ]'
    for name in OK Allow; do ask -e "tell application \"System Events\" to tell process \"UserNotificationCenter\" to click button \"$name\" of window 1" >/dev/null; done; sleep 4
fi
ok "Finder brings back an older meal" '[ "$(cat "$box/older.txt" 2>/dev/null)" = older ]'
echo "again" > "$box/again.txt"; say "drop 0 0 $box/again.txt" 68; say menu; say "pick 100" 5
ok "and the next time nobody is asked" '[ "$(cat "$box/again.txt" 2>/dev/null)" = again ]'; shot 24-second-time
# Finder shows the Trash of every disk as one, and must not hand over the wrong one.
hdiutil create -quiet -size 4m -fs HFS+ -volname Twin "$play/twin.dmg" && hdiutil attach -quiet -nobrowse "$play/twin.dmg"
echo disk > /Volumes/Twin/twin.txt; echo home > "$box/twin.txt"
ask -e 'tell application "Finder" to delete (POSIX file "/Volumes/Twin/twin.txt" as alias)' >/dev/null
say "drop 0 0 $box/twin.txt" 68; ls -A /Volumes/Twin/.Trashes/* "$HOME/.Trash" | grep twin
say menu; say "pick 100" 6
ok "two with one name stay where they are" '[ ! -e "$box/twin.txt" ] && [ "$(cat "$HOME/.Trash/twin.txt")" = home ] && ls -d "$box"/Back* 2>/dev/null | wc -l | grep -q 0'
hdiutil detach -quiet -force /Volumes/Twin
say menu; say "pick 100" 6; ok "and alone it comes back" '[ "$(cat "$box/twin.txt" 2>/dev/null)" = home ]'
ask -e 'tell application "BlotTest" to quit' >/dev/null || pkill -x BlotTest
sleep 1.5; pkill -x BlotTest; cp "$play/log.txt" "$out/guard-log.txt"
echo "guard.sh, $fails checks failed"; [ "$fails" = 0 ]
