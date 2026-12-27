#!/bin/bash
# Opens the window where he becomes somebody else, uses it like a person would and
# takes pictures. trial.sh runs this, on a Mac that nobody is using.
#
#   chooser.sh BlotTest.app hands out
set -uo pipefail
app=$1 hands=$2 out=$3
play=$(mktemp -d)/play; mkdir -p "$play"
ask() { perl -e 'alarm 12; exec @ARGV' osascript "$@"; }
event() { ask -e "tell application \"System Events\" to $1"; }
shot() { screencapture -x "$out/$1.png" || echo "no picture of $1"; }
say() { printf '%s\n' "$1" > "$play/o"; mv "$play/o" "$play/orders.txt"; sleep "${2:-.6}"; }
now() { say "chooser tell" .7; grep '^chooser' "$play/log.txt" | tail -1; }
shape() { sed -n 's/^shape //p' "$play/settings.txt"; }
ok() { if eval "$2"; then echo "ok, $1"; else echo "FAIL $1"; now; shot "30-fail-$SECONDS"; fi; }
where() { say "chooser where $1" .7; grep '^chooser where' "$play/log.txt" | tail -1 | cut -d' ' -f3-4; }
click() { local x y; read -r x y <<< "$(where "$1")"; "$hands" click "$x" "$y"; sleep "${2:-.6}"; }
front() { ask -e 'tell application "System Events" to get name of first process whose frontmost is true'; }
busy() { local a b; a=$(ps -o time= -p "$pid"); sleep "$2"; b=$(ps -o time= -p "$pid"); echo "$1, processor time $a to $b in $2 s, memory $(ps -o rss= -p "$pid") KB"; }

open -n --env BLOT_HOME="$play" "$app"
for _ in $(seq 60); do grep -q 'on Floor act Rest\|on Edge.*act Rest' "$play/log.txt" 2>/dev/null && break; sleep .25; done
pid=$(pgrep -x BlotTest | tail -1)
open -a Finder; sleep 1; busy "Before" 4

echo "-- Through his own menu"
read -r _ x y _ <<< "$(grep '^now' "$play/log.txt" | tail -1)"
"$hands" move "$x" "$y"; sleep .3; "$hands" right "$x" "$y"; sleep 1
event 'keystroke "turn into"'; sleep .4; shot 30-menu; event 'key code 36'; sleep 1.5
shot 31-everyone; now; echo "in front is $(front)"
ok "the window has the keyboard" '[[ $(now) == *"key true active true"* ]]'

echo "-- Typing"
event 'keystroke "ow"'; sleep .7; shot 32-found; ok "it finds the owl" '[[ $(now) == *"hot Tile"*"shown "?" "* ]]'
event 'key code 36'; sleep 2.5; shot 33-owl; ok "Return turns him into it" '[ "$(shape)" = Owl ]'
event 'key code 53'; sleep .3; event 'keystroke "zzz"'; sleep .5; shot 34-nobody; event 'key code 53'; sleep .6
ok "Escape shows everyone again" '[[ $(now) == *"shown 90"* ]]'
event 'key code 125'; event 'key code 124'; sleep .5; shot 35-arrows

echo "-- The mouse"
say "chooser show Dragon" 1; read -r x y <<< "$(where Dragon)"; "$hands" move "$x" "$y"
for n in 1 2 3; do sleep .15; shot "36-hover-$n"; done; now
"$hands" click "$x" "$y"; sleep .5; shot 37-spins; sleep 2.5; ok "a click turns him into it" '[ "$(shape)" = Dragon ]'
"$hands" move "$x" $((y - 128)); sleep .3; "$hands" wheel -6; sleep 1; shot 38-scrolled; now
"$hands" move 5 400; sleep 4; ok "it rests when nobody touches it" '[[ $(now) == *"paused true"* ]]'
busy "Open and left alone" 5

echo "-- For people who listen to it"
event 'tell process "BlotTest" to get description of first button of UI element 1 of scroll area 1 of window 1'
event 'tell process "BlotTest" to get {name, position, size} of (first button of UI element 1 of scroll area 1 of window 1 whose description is "Fox")'; say "chooser show Fox"; where Fox
event 'tell process "BlotTest" to click (first button of UI element 1 of scroll area 1 of window 1 whose description is "Fox")'; sleep 1.5
ok "VoiceOver can press a creature" '[ "$(shape)" = Fox ]'

echo "-- The mixer"
event 'tell process "BlotTest" to click button "Mix your own" of toolbar 1 of window 1' || say "chooser press mix"; sleep 1.5; shot 40-mixer; now
click dice 1.5; shot 41-rolled; ok "the dice make a mix" '[[ $(shape) == *+*+*+* ]]'; shape
click "more 0" .3; click "more 0" .3; click "less 3" 1.5; shot 42-changed; shape
click "reel 1" 1; shot 43-whose-head; event 'keystroke "goat"'; sleep .4; event 'key code 36'; sleep 1.5; shot 44-goat
ok "a part can be picked from everyone" '[[ $(shape) == *+goat+*+* ]]'
event 'keystroke "c" using command down'; sleep .5; shot 45-copied; ok "the recipe is on the clipboard" '[ "$(pbpaste)" = "$(shape)" ]'
printf 'look https://blot.ubali.dev/#tiger+bunny+dragon+bee' | pbcopy; click paste 1.5; shot 46-pasted
ok "a link can be pasted" '[ "$(shape)" = tiger+bunny+dragon+bee ]'
echo hello | pbcopy; click paste .7; shot 47-no-recipe
event 'key code 48'; event 'key code 48'; sleep .4; shot 48-tabbed; busy "The mixer" 4

echo "-- Dark"
event 'tell appearance preferences to set dark mode to true'; sleep 2.5; shot 50-dark-mixer; now
event 'key code 53'; sleep 1; shot 51-dark-everyone; say "chooser show Peacock" 1; shot 52-dark-further
say "chooser sharp 2" 2.5; say "chooser photo $out/53-sharp-dark.png" 1
event 'tell appearance preferences to set dark mode to false'; sleep 2.5; say "chooser sharp 2" 2.5; say "chooser photo $out/54-sharp-light.png" 1
say "chooser press mix" 2; say "chooser photo $out/55-sharp-mixer.png" 1; now; say "chooser sharp 1" .3
say "chooser size 540 430" 1.5; shot 56-small-mixer; say "chooser press back" 1.5; shot 57-small-everyone
say "chooser size 1000 600" 1.5; shot 58-wide; say "chooser size 720 480"

echo "-- Away with it"
event 'keystroke "w" using command down'; sleep 1; ok "Command W closes it" '[[ $(now) == "chooser is closed" ]]'; echo "in front is $(front)"; shot 60-closed
busy "Closed again" 4
say "pick 40" 1.5; shot 61-mixed-again; event 'key code 53'; sleep .5; event 'key code 53'; sleep 1; ok "Escape closes it" '[[ $(now) == "chooser is closed" ]]'
cat "$play/settings.txt"
ask -e 'tell application "BlotTest" to quit' 2>/dev/null || pkill -x BlotTest
cp "$play/log.txt" "$out/chooser.txt"
exit 0
