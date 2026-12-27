#!/bin/bash
# Lives with the packaged Blot for a few minutes on a spare Mac and writes down
# what happened. It moves the real pointer and changes the screen, so it is only
# for a Mac that nobody is using, such as the ones GitHub lends.
#
#   trial.sh Blot-Mac.dmg BlotTest.app out
set -uo pipefail
dmg=$1 test_app=$2 out=$3
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"; out=$(cd "$out" && pwd)
exec > >(tee "$out/report.txt") 2>&1
t() { printf '\n== %s (%ss)\n' "$1" "$SECONDS"; }
# Never waits long for a dialog that nobody is there to answer.
ask() { perl -e 'alarm 8; exec @ARGV' osascript "$@"; }
shot() { screencapture -x "$out/$1.png" || echo "no picture of $1"; }
hands=$(mktemp -d)/hands
swiftc -O -suppress-warnings "$here/hands.swift" -o "$hands"

home="$HOME/Library/Application Support/Blot"
scrap="$HOME/Blot trial"; mkdir -p "$scrap"

# Where Blot is on the screen. Its middle first and then the box around it.
find_blot() {
    local id x y w h _
    read -r id _ x y w h _ < <("$hands" windows "${1:-Blot}" | awk '$5 > 60 && $6 > 60' | head -1)
    [ -n "${id:-}" ] || { echo "not shown"; return 1; }
    screencapture -x "$out/now.png"
    "$hands" find "$out/now.png" "$x" "$y" "$w" "$h"
}
where() { find_blot "${1:-Blot}" | tee -a "$out/places.txt"; }
# Puts its middle into x and y, and keeps looking for a moment if it is hidden.
at() { local n a b; for n in 1 2 3 4 5; do read -r a b _ < <(where); [ "${a:-no}" -gt 0 ] 2>/dev/null && { x=$a y=$b; return; }; sleep .4; done; x=${x:-512} y=${y:-690}; echo "could not find it, so it is still at $x $y"; }
# Something that is dragged to the top of the screen opens Mission Control, so nothing is brought to him up there.
low() { for _ in $(seq 40); do at; [ "$y" -gt 400 ] && return; sleep 1; done; echo "he stays up there"; }
wait_for() { local n=0; until eval "$2"; do sleep .25; n=$((n + 1)); [ $n -lt $(($1 * 4)) ] || return 1; done; }

t "This Mac"
sw_vers; uname -m; csrutil status; spctl --status
"$hands" screens
ask -e 'tell application "System Events" to tell every desktop to set picture to "/System/Library/Desktop Pictures/Solid Colors/Silver.png"'
sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" "select service, client, auth_value from access" 2>/dev/null | grep -iE "blot|Accessibility.*bash|ScreenCapture.*bash|AllFiles" 

t "The disk image"
hdiutil attach -noautoopen "$dmg" | tail -1
ls -la /Volumes/Blot
open /Volumes/Blot; sleep 4; shot 01-disk-image
ask -e 'tell application "Finder" to close every window' >/dev/null 2>&1
ditto /Volumes/Blot/Blot.app /Applications/Blot.app
hdiutil detach -quiet /Volumes/Blot
codesign -dv /Applications/Blot.app 2>&1 | grep -E 'Identifier|Signature|Format'
codesign --verify --deep --strict /Applications/Blot.app && echo "The signature holds"
lipo -archs /Applications/Blot.app/Contents/MacOS/Blot
strings /Applications/Blot.app/Contents/MacOS/Blot | grep -c orders.txt | sed 's/^/Mentions of the test hook in the released app /'
ls /Applications/Blot.app/Contents/Resources

t "The first day"
open /Applications/Blot.app
for n in 1 2 3 4; do sleep 1.5; shot "02-hatch-$n"; done
sleep 3; pgrep -lx Blot; where
shot 03-awake
for n in 1 2 3 4; do "$hands" move $((300 + n * 20)) 300; sleep 3; shot "03-hello-$n"; done
cat "$home/settings.txt"
sudo perl -e 'alarm 10; exec @ARGV' sfltool dumpbtm 2>/dev/null | grep -B2 -A12 -i 'blot' | head -40

t "A window to stand on"
"$hands" window 500 480 640 380 Notes >/dev/null 2>&1 & win=$!
sleep 2
carry() { # Picks Blot up with the real pointer and lets go above a place.
    local x y
    at; "$hands" move "$x" "$y"; sleep .3; "$hands" down "$x" "$y"; sleep .25
    "$hands" drag "$1" "$2" 1; sleep .3; shot "04-held-$3"; "$hands" up "$1" "$2"
}
carry 700 230 first; sleep 2.5; where; shot 04-on-the-window
kill $win; sleep .35; shot 05-window-just-closed; sleep .4; shot 05-falling; sleep 2.5; where; shot 05-landed

t "What it costs"
pid=$(pgrep -x Blot)
cost() { local a b; a=$(ps -o time= -p "$pid"); sleep "$2"; b=$(ps -o time= -p "$pid"); echo "$1, processor time $a to $b in $2 s, memory $(ps -o rss= -p "$pid") KB"; }
cost "Up and about" 15
sample "$pid" 4 -mayDie -file "$out/sample.txt" >/dev/null 2>&1
footprint -p "$pid" 2>/dev/null | grep -m1 -i footprint

t "A real drag"
echo "keep me safe" > "$scrap/letter.txt"; before=$(shasum < "$scrap/letter.txt"; stat -f '%i %m %p' "$scrap/letter.txt")
"$hands" source "$scrap/letter.txt" 300 400 200 160 >> "$out/drags.txt" 2>&1 & src=$!
sleep 1.5
feed() {
    local x y
    low; "$hands" move 400 500; "$hands" down 400 500; sleep .2; "$hands" drag 420 530 .3
    at; "$hands" drag $((x + 130)) "$y" .7; sleep .5; shot "$1-coming"
    at; "$hands" drag "$x" "$y" .4; sleep .6; shot "$1-open"
    [ "${2:-}" = beside ] && { "$hands" drag $((x + 75)) $((y - 40)) .3; sleep .3; x=$((x + 75)); y=$((y - 40)); }
    "$hands" up "$x" "$y"
}
feed 06-beside beside; sleep 1.5; echo "beside it the letter went to $(ls "$scrap/letter.txt" "$HOME/Desktop/letter.txt" 2>/dev/null)"
[ -e "$HOME/Desktop/letter.txt" ] && mv "$HOME/Desktop/letter.txt" "$scrap/"; sleep 1
feed 07-meal; sleep .8; shot 07-eating; ls "$scrap"; cat "$home/meals.txt" 2>/dev/null
if [ ! -e "$scrap/letter.txt" ]; then
    sleep 4.5; at; "$hands" click "$x" $((y + 8)); sleep .8; shot 08-giving-back; sleep 1.5
    ls "$scrap"; after=$(shasum < "$scrap/letter.txt"; stat -f '%i %m %p' "$scrap/letter.txt")
    [ "$before" = "$after" ] && echo "It came back unchanged" || echo "BEFORE $before AFTER $after"
    echo "still on the list $(wc -c < "$home/meals.txt") bytes"
fi
kill $src

t "Out of Finder, with a slow and shaky hand"
# Every file gets a folder of its own, so that it is always shown in the same place.
fresh() { one="$HOME/Files/$n"; mkdir -p "$one"; echo "letter $n" > "$one/$1"; ask -e "tell application \"Finder\" to set target of front window to (POSIX file \"$one\")" >/dev/null; sleep 2; }
mkdir -p "$HOME/Files"; open "$HOME/Files"; sleep 3
ask -e 'tell application "Finder" to set bounds of front window to {60, 60, 620, 420}' >/dev/null
ask -e 'tell application "Finder" to set sidebar width of front window to 155' >/dev/null
side=$(ask -e 'tell application "Finder" to get sidebar width of front window'); echo "the list on the left is ${side:-of unknown size} wide"
fx=$((60 + ${side:-155} + 66)) fy=157 n=0
for hold in .1 .7 1.6 bubble; do
    n=$((n + 1)); fresh "finder $n.txt"; low
    # A busy Mac does not always notice that somebody wants to drag this.
    for _ in 1 2 3 4; do
        was=$("$hands" drags); "$hands" move $fx $fy; sleep .2; "$hands" down $fx $fy; sleep .25; "$hands" drag $((fx + 30)) $((fy + 20)) .3
        sleep .3; [ "$("$hands" drags)" != "$was" ] && break
        echo "Finder did not pick up finder $n.txt"; "$hands" up $((fx + 30)) $((fy + 20)); sleep 1.5
    done
    at; "$hands" drag $((x + (n % 2) * 18)) $((y - 6)) .8; sleep .5; "$hands" drag $((x + (n % 2) * 18)) "$y" .1; shot "08-from-finder-$n"; "$hands" up $((x + (n % 2) * 18)) "$y"
    sleep 4.5; grep -q "finder $n.txt" "$home/meals.txt" 2>/dev/null || { echo "FAIL finder $n.txt was not eaten, it is at $(ls "$one/finder $n.txt" "$HOME/Desktop/finder $n.txt" 2>/dev/null)"; shot "08-not-eaten-$n"; rm -f "$HOME/Desktop/finder $n.txt"; continue; }
    shot "08-fed-$n"; at
    if [ "$hold" = bubble ]; then "$hands" click "$x" $((y - 75))
    else "$hands" move "$x" $((y + 6)); "$hands" down "$x" $((y + 6)); sleep "$hold"; "$hands" drag $((x + 3 * n)) $((y + 6)) .1; "$hands" up $((x + 3 * n)) $((y + 6)); fi
    sleep 2.5; [ "$(cat "$one/finder $n.txt" 2>/dev/null)" = "letter $n" ] && echo "ok, eaten and back after a press of $hold" || { echo "FAIL finder $n.txt did not come back after $hold"; shot "08-not-back-$n"; }
done

t "Thrown at him in a hurry"
for go in "0.15 0" "0.15 0.06" "0.3 0" "0.3 0.06" "0.6 0" "0.6 0.2" "0.15 0" "0.3 0" "0.6 0"; do
    n=$((n + 1)); fresh "quick $n.txt"; low
    "$hands" throw $fx $fy "$x" "$y" $go; sleep 1.6
    if grep -q "quick $n.txt" "$home/meals.txt" 2>/dev/null; then echo "$go taken"
    elif [ -e "$HOME/Desktop/quick $n.txt" ]; then echo "$go FAIL it is on the desktop"; shot "08-thrown-$n"; rm -f "$HOME/Desktop/quick $n.txt"
    else echo "$go FAIL it stayed where it was"; shot "08-thrown-$n"; fi
done
# The same quick hand with an ordinary window, to see what macOS itself can do.
"$hands" target 700 180 260 200 > "$out/plain.txt" 2>&1 & plain=$!; sleep 1.5
for go in "0.15 0" "0.15 0.06" "0.15 0" "0.3 0"; do
    n=$((n + 1)); fresh "plain $n.txt"; "$hands" throw $fx $fy 830 290 $go; sleep 1.6
    if grep -q "plain $n.txt" "$out/plain.txt"; then echo "$go an ordinary window took it"; else echo "$go an ordinary window did not get it either"; fi
    rm -f "$HOME/Desktop/plain $n.txt"
done
kill $plain
ask -e 'tell application "Finder" to close every window' >/dev/null 2>&1

t "The menu"
at; "$hands" button; "$hands" right "$x" "$y"; sleep 1.2; shot 09-menu-still
ask -e 'tell application "System Events" to key code 53' >/dev/null 2>&1; sleep .5
"$hands" move $((x - 200)) $((y - 200)); sleep .3
at; "$hands" move "$x" "$y"; sleep .3; "$hands" right "$x" "$y"; sleep 1.2; shot 09-menu
ask -e 'tell application "System Events" to key code 53' >/dev/null 2>&1; "$hands" click 1200 60; sleep .5

t "Only one"
open /Applications/Blot.app; sleep .7; shot 10-waves; /Applications/Blot.app/Contents/MacOS/Blot >/dev/null 2>&1 & sleep 1.5
echo "$(pgrep -x Blot | wc -l) running"

t "A film, another size of screen, the screen asleep"
"$hands" full 300 200 800 500 >/dev/null 2>&1 & film=$!
sleep 4.5; echo "in full screen, $(where)"; shot 11-film; kill $film; sleep 2.5; echo "afterwards, $(where)"
"$hands" mode 5 & sleep 3; echo "smaller screen, $(where)"; shot 12-other-size; wait $!; sleep 2; echo "the old size again, $(where)"; shot 12-old-size-again
"$hands" windows Blot
pmset displaysleepnow; sleep 5; echo "screen asleep, $(where)"; "$hands" session | grep -iE 'lock|console'; cost "Screen asleep" 5
caffeinate -u -t 3; sleep 2; echo "awake again, $(where)"; shot 13-awake-again

t "Goodbye and hello"
grep -E '^(seed|born|meals|pets)' "$home/blot.txt" | head
ask -e 'tell application "Blot" to quit' || { echo "asked with a signal instead"; pkill -x Blot; }
wait_for 6 '! pgrep -qx Blot' && echo "It left" || echo "IT IS STILL HERE"
cp "$home/blot.txt" "$out/mind-before.txt"
open /Applications/Blot.app; sleep 4; shot 14-second-day; pgrep -lx Blot; where
grep -E '^(seed|born|meals|pets)' "$home/blot.txt" | head
ask -e 'tell application "Blot" to quit' 2>/dev/null || pkill -x Blot; sleep 1.5

t "The careful tests, with the strings"
play=$(mktemp -d)/play; mkdir -p "$play"
say() { printf '%s\n' "$1" > "$play/o"; mv "$play/o" "$play/orders.txt"; sleep "${2:-.6}"; }
last() { tail -1 "$play/log.txt"; }
# Through open, so that macOS treats it like any app and not as part of this script.
open -n --env BLOT_HOME="$play" "$test_app"; wait_for 15 "grep -q 'on Floor act Rest\|on Edge.*act Rest' '$play/log.txt' 2>/dev/null"; last
for f in a.txt b.txt; do echo "$f" > "$scrap/$f"; done; mkdir -p "$scrap/box"; echo in > "$scrap/box/in.txt"
say "drop 70 -10 $scrap/a.txt" 1; grep -c missed "$play/log.txt" | sed 's/^/drops that missed /'; ls "$scrap"
say "drop 0 0 $scrap/a.txt" 6; ls "$scrap"; last; cat "$play/meals.txt"
say "near 0 6"; say press .1; say release 2.5; say real; echo "after a press on its belly"; ls "$scrap"; last
say "drop 0 0 $scrap/box" 2; last; ls "$scrap"; say "drop 0 0 $scrap/box" 6; ls "$scrap"
say menu .5; grep '^menu' "$play/log.txt" | tail -14
say "pick 100" 3; ls -R "$scrap"; last
say "drop 0 0 $scrap/b.txt" 5; echo new > "$scrap/b.txt"; say menu; say "pick 100" 3; head "$scrap"/b*.txt; last; shot 15-came-back-renamed
ask -e 'tell application "Finder" to close every window' >/dev/null 2>&1
for n in $(seq 50 60); do say "pick $n" .5; last | sed -E 's/.*act (.*) undo.*/trick '$n' \1/'; [ $n = 55 ] && shot 18-wave; sleep 1.6; done
say "pick 17" 3; last | sed -E 's/ undo.*//'; shot 18-dance; sleep 18; say "pick 18" 1; last | sed -E 's/ undo.*//'; sleep 9; last | sed -E 's/ undo.*//'
say "pick 21" 2.5; last | sed -E 's/ undo.*//'; say "pick 23" 4; last | sed -E 's/ undo.*//'; shot 18-sits-on-it; say "pick 50" 3
say "pick 16" 4; last | sed -E 's/ undo.*//'; say "pick 50" 2
say "pick 4" 1; say "pick 4" .5; last | sed -E 's/.*says/sound says/'; shot 18-sound; sleep 1
say "name Pip"; say "pick 14" 4; shot 18-surprise; grep shape "$play/settings.txt"; say "wear Blot" 3
say "pick 10" 1; shot 19-ball; sleep 4; shot 19-ball-later; last
ball() { tail -1 "$play/log.txt" | sed -nE 's/.*ball Some\(V2 \{ x: ([0-9.-]+), y: ([0-9.-]+) \}\).*/\1 \2/p' | awk '{ printf "%d %d", $1, $2 }'; }
read -r x y <<< "$(ball)"; echo "ball at $x $y"
"$hands" move "$x" "$y"; sleep .4; "$hands" down "$x" "$y"; sleep .2; "$hands" drag $((x - 60)) $((y - 250)) .5; sleep .2; shot 19-ball-in-hand; echo "held at $(ball)"
"$hands" drag $((x + 60)) $((y - 350)) .1; "$hands" up $((x + 60)) $((y - 350)); "$hands" button; sleep .2; shot 19-ball-thrown; sleep 2; echo "came down at $(ball)"
say "pick 10" 2; say "pick 11" 4; shot 20-focus; say menu; grep '^menu' "$play/log.txt" | tail -18; say "pick 13" 1
say "focus 6" 8; shot 20-time-is-up; last; say "pick 1" 5; shot 20-clip; ls "$play" "$play/clips" 2>/dev/null | tail -3
say "pick 8" 2; shot 21-diary; say "pick 9" 2; shot 22-name; ask -e 'tell application "System Events" to key code 53' >/dev/null 2>&1; sleep .5
last; head -c 600 "$play/diary.txt"; echo
mkdir "$scrap/many"; for n in $(seq 1500); do echo $n > "$scrap/many/$n"; done
all=$(ls "$scrap/many" | sed "s|^|$scrap/many/|" | paste -sd'|' -)
say "drop 0 0 $all" 1.5; last; say "drop 0 0 $all" .7; ask -e 'tell application "BlotTest" to quit' 2>/dev/null || pkill -x BlotTest
wait_for 8 '! pgrep -qx BlotTest'; echo "left mid meal with $(ls "$scrap/many" | wc -l) files not eaten and $(wc -l < "$play/meals.txt") written down"
cut -f5 "$play/meals.txt" | while read -r f; do [ -e "$f" ] && rm -rf "$f"; done
cp "$play/log.txt" "$out/strings.txt"

t "A Trash that macOS guards"; bash "$here/guard.sh" "$test_app" "$hands" "$out"

t "The diary and the music"; bash "$here/diary.sh" "$test_app" "$out" "$hands"

t "The window where he becomes somebody else"
bash "$here/chooser.sh" "$test_app" "$hands" "$out"

t "Crash reports"
ls ~/Library/Logs/DiagnosticReports /Library/Logs/DiagnosticReports 2>/dev/null | grep -i blot || echo none
cp ~/Library/Logs/DiagnosticReports/*lot* "$out/" 2>/dev/null
t "What macOS says to a stranger"
rm -rf /Applications/Blot.app; hdiutil attach -quiet -noautoopen "$dmg"; ditto /Volumes/Blot/Blot.app /Applications/Blot.app; hdiutil detach -quiet /Volumes/Blot
xattr -w com.apple.quarantine "0081;$(printf %x "$(date +%s)");Safari;$(uuidgen)" /Applications/Blot.app
spctl --assess --verbose=2 /Applications/Blot.app
spctl --status
# The command waits until somebody answers.
open /Applications/Blot.app & sleep 6; shot 16-first-warning; pgrep -lx Blot || echo "macOS did not let it start"
ask -e 'tell application "System Events" to tell process "CoreServicesUIAgent" to click button "Done" of window 1' || "$hands" click 510 371
sleep 1.5; shot 16-after-done; pgrep -lx Blot || echo "macOS did not let it start"
open "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Security" & sleep 6; shot 17-settings

t "Done"
kill $(jobs -p) 2>/dev/null
exit 0
