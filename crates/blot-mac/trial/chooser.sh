#!/bin/bash
# Opens the window where he becomes somebody else, uses it like a person would and
# takes pictures. trial.sh runs this, on a Mac that nobody is using. The last line
# says how many checks failed.
#
#   chooser.sh BlotTest.app hands out
set -uo pipefail
app=$1 hands=$2 out=$3
play=$(mktemp -d)/play; mkdir -p "$play"
checks=0 fails=0 ended=
trap 'cp "$play/log.txt" "$out/chooser.txt"; [ "$ended" ] || echo "FAIL chooser.sh stopped before its end"; echo "chooser.sh, $fails of $checks checks failed"' EXIT
ask() { perl -e 'alarm 12; exec @ARGV' osascript "$@" 2>&1; }
event() { ask -e "tell application \"System Events\" to $1"; }
shot() { screencapture -x "$out/$1.png" || echo "no picture of $1"; }
say() { printf '%s\n' "$1" > "$play/o"; mv "$play/o" "$play/orders.txt"; sleep "${2:-.6}"; }
now() { say "chooser tell" .7; grep '^chooser' "$play/log.txt" | tail -1; }
shape() { sed -n 's/^shape //p' "$play/settings.txt"; }
ok() { checks=$((checks + 1)); if eval "$2"; then echo "ok, $1"; else fails=$((fails + 1)); echo "FAIL $1"; now; echo "shape $(shape)"; shot "30-fail-$fails"; fi; }
where() { say "chooser where $1" .7; grep '^chooser where' "$play/log.txt" | tail -1 | cut -d' ' -f3-4; }
# He may stand in front of a button, and then a person puts him somewhere else first.
clear_off() {
    local _ bx by to=900; read -r _ bx by _ <<< "$(grep '^now' "$play/log.txt" | tail -1)"
    [ $((($1 - bx) ** 2)) -lt 4900 ] && [ $((($2 - by) ** 2)) -lt 8100 ] || return
    [ "$bx" -gt 500 ] && to=60; echo "he stands in front of it, so he is carried away"
    "$hands" move "$bx" "$by"; sleep .3; "$hands" down "$bx" "$by"; sleep .2; "$hands" drag $to 640 .8; sleep .2; "$hands" up $to 640; sleep 2
}
click() { local x y; read -r x y <<< "$(where "$1")"; clear_off "$x" "$y"; "$hands" click "$x" "$y"; sleep "${2:-.6}"; }
busy() { local a b; a=$(ps -o time= -p "$pid"); sleep "$2"; b=$(ps -o time= -p "$pid"); echo "$1, processor time $a to $b in $2 s, memory $(ps -o rss= -p "$pid") KB"; }
# Finds him, opens his menu with the real pointer and picks the entry by its name.
# Nothing else will do, because macOS only brings an app forward for a real hand.
menu() {
    local _ x=-99 y=-99 a b n on
    for n in $(seq 60); do
        a=$x b=$y; read -r _ x y _ <<< "$(grep '^now' "$play/log.txt" | tail -1)"
        [ $(((x - a) ** 2 + (y - b) ** 2)) -lt 16 ] || { sleep .7; continue; }
        on=$(grep '^now' "$play/log.txt" | tail -1)
        "$hands" move "$x" "$y"; sleep .3; "$hands" right "$x" "$y"; sleep 1
        "$hands" windows BlotTest | awk '$2 == 101 { found = 1 } END { exit !found }' && break
        # He may have walked off or let go of a wall, and then a person tries again.
        event 'key code 53'; sleep .5
        case "$on $(grep '^now' "$play/log.txt" | tail -1)" in
        *"on Floor act Rest"*"on Floor act Rest"*) fails=$((fails + 1)); echo "FAIL he sat there and the click did nothing, $on" ;;
        *) echo "he was gone before the click, $on" ;;
        esac
    done
    event 'keystroke "turn into"'; sleep .4; shot "$1"; event 'key code 36'; sleep 1.5
}
# One fault should be counted once, so the test goes to the mixer itself if it is somewhere else.
mixer() {
    case $(now) in
    *"page Mix"*) ;;
    *"page Pick"*) echo "left on the wrong page, going back"; say "chooser press back" 1 ;;
    *) echo "not in the mixer, going there"; say "chooser press mix" 1 ;;
    esac
}
# What VoiceOver gets to see. His own body is a window too, so windows go by their name.
ax() { ask -e 'tell application "System Events" to tell process "BlotTest"' -e "$1" -e 'end tell'; }
all='window "What should Blot be?"' bench='window "Mix your own"'
everyone="(first UI element of scroll area 1 of $all whose description is \"Everyone\")"
table="(first UI element of $bench whose description is \"Mixer\")"
tool() { echo "(first UI element of toolbar 1 of $all whose name is \"$1\" or title is \"$1\" or description is \"$1\")"; }
middle() { ax "get {position, size} of $1" | awk -F'[, ]+' 'NF == 4 && $1 ~ /^[0-9]+$/ { printf "%d %d", $1 + $3 / 2, $2 + $4 / 2 }'; }
near() { awk 'NR == 1 { a = $1; b = $2 } NR == 2 { exit !(b > 0 && $2 > 0 && (a - $1) ^ 2 + (b - $2) ^ 2 < 20) }' <<< "$1"$'\n'"$2"; }
press_tool() { local x y; read -r x y <<< "$(middle "$(tool "$1")")"; echo "$1 is at ${x:-no place} ${y:-}"; [ -n "${y:-}" ] && "$hands" click "$x" "$y"; sleep 1.5; }

open -n --env BLOT_HOME="$play" "$app"
for _ in $(seq 60); do grep -q 'on Floor act Rest\|on Edge.*act Rest' "$play/log.txt" 2>/dev/null && break; sleep .25; done
pid=$(pgrep -x BlotTest | tail -1)
open -a Finder; sleep 1; busy "Before" 4

echo "-- A click while he is up in the air"
for late in 0 .08 .16 .24; do
    read -r _ x y _ <<< "$(grep '^now.*act Rest' "$play/log.txt" | tail -1)"
    "$hands" move "$x" "$y"; sleep .4; say "pick 50" "$late"; "$hands" right "$x" "$y"; sleep .5
    ok "his menu opens, $(grep '^now' "$play/log.txt" | tail -1 | cut -d' ' -f3) and not $y" '"$hands" windows BlotTest | awk "\$2 == 101 { n = 1 } END { exit !n }"'
    event 'key code 53'; sleep 2
done

echo "-- Through his own menu"
menu 30-menu; shot 31-everyone; now
ok "the window has the keyboard" '[[ $(now) == *"key true active true"* ]]'

echo "-- Typing"
event 'keystroke "ow"'; sleep .7; shot 32-found; ok "it finds the owl" '[[ $(now) == *"hot Tile"*"shown "?" "* ]]'
event 'key code 36'; sleep 2.5; shot 33-owl; ok "Return turns him into it" '[ "$(shape)" = Owl ]'
event 'key code 53'; sleep .3; event 'keystroke "zzz"'; sleep .5; shot 34-nobody; ok "nobody is called zzz" '[[ $(now) == *"shown 0 "* ]]'
event 'key code 53'; sleep .6; ok "Escape shows everyone again" '[[ $(now) == *"shown 90"* ]]'
good=0; for who in Cat Puppy Hamster Mouse; do
    read -r x y <<< "$(where "$who")"; "$hands" move "$x" "$y"; sleep .4; event 'keystroke "ow"'; sleep .9
    [[ $(now) == *"hot Tile"*"shown "?" "* ]] && good=$((good + 1)); event 'key code 53'; sleep .5
done
ok "a pointer that rests on the page does not take it away" '[ "$good" = 4 ]'
event 'key code 125'; event 'key code 124'; sleep .5; shot 35-arrows

echo "-- The mouse"
say "chooser show Dragon" 1; read -r x y <<< "$(where Dragon)"; "$hands" move "$x" "$y"
for n in 1 2 3; do sleep .15; shot "36-hover-$n"; done; now
"$hands" click "$x" "$y"; sleep .5; shot 37-spins; sleep 2.5; ok "a click turns him into it" '[ "$(shape)" = Dragon ]'
from=$(now); "$hands" move "$x" $((y - 128)); sleep .3; "$hands" wheel -6; sleep 1; shot 38-scrolled
ok "the wheel scrolls" '[ "$(now | sed "s/.*scroll \([0-9]*\).*/\1/")" -gt "$(sed "s/.*scroll \([0-9]*\).*/\1/" <<< "$from")" ]'
"$hands" move 5 400; sleep 4; ok "it rests when nobody touches it" '[[ $(now) == *"paused true"* ]]'
busy "Open and left alone" 5

echo "-- For people who listen to it"
echo "windows $(ax 'get name of windows')"
echo "in the window $(ax "get description of UI elements of $all")"
echo "in the toolbar $(ax "get name of UI elements of toolbar 1 of $all")"
found=$(ax "count buttons of $everyone"); echo "$found buttons"
ok "VoiceOver finds all of them" '[[ $found -gt 0 && $(now) == *"shown $found "* ]]'
say "chooser show Fox" 1; fox="(first button of $everyone whose description is \"Fox\")"
seen=$(where Fox) heard=$(middle "$fox"); echo "the fox is at $seen and VoiceOver looks at $heard"
ok "VoiceOver looks in the right place" 'near "$seen" "$heard"'
say "chooser type fox" 1; seen=$(where Fox) heard=$(middle "$fox"); echo "alone on the page it is at $seen and VoiceOver looks at $heard"
ok "also on a short page" 'near "$seen" "$heard"'; say "chooser type " 1
ax "get name of actions of $fox"; ax "perform action \"AXPress\" of $fox"; sleep 1.5
ok "VoiceOver can press a creature" '[ "$(shape)" = Fox ]'

echo "-- The mixer"
press_tool "Surprise me"; sleep 1; shot 39-surprise; ok "Surprise me picks somebody else" '[[ -n $(shape) && $(shape) != Fox && $(shape) != *+* && $(now) == *"page All"* ]]'; shape
press_tool "Mix your own"; shot 40-mixer; ok "the toolbar leads to the mixer" '[[ $(now) == *"page Mix"* ]]'; mixer
old=$(shape); click dice 1.5; shot 41-rolled; ok "the dice make a mix" '[[ $(shape) == *+*+*+* && $(shape) != "$old" ]]'
IFS=+ read -r body head tail coat <<< "$(shape)"; echo "$body $head $tail $coat"
click "more 0" .3; click "more 0" .3; click "less 3" 1.5; shot 42-changed; IFS=+ read -r a b c d <<< "$(shape)"; echo "$a $b $c $d"
ok "the arrows change the body and the coat and nothing else" '[[ $a != "$body" && $b = "$head" && $c = "$tail" && $d != "$coat" && $(now) == *"page Mix"* ]]'; mixer
click "reel 1" 1; shot 43-whose-head; ok "a click on a part shows everyone" '[[ $(now) == *"page Pick(Head)"* ]]'
event 'keystroke "goat"'; sleep .4; event 'key code 36'; sleep 1.5; shot 44-goat
ok "a part can be picked from everyone" '[ "$(shape)" = "$a+goat+$c+$d" ]'; mixer
echo nothing | pbcopy; event 'keystroke "c" using command down'; sleep .5; shot 45-copied; ok "the recipe is on the clipboard" '[[ $(shape) == *+*+*+* && $(pbpaste) = "$(shape)" ]]'
echo nothing | pbcopy; click copy .5; ok "the button copies it too" '[[ $(shape) == *+*+*+* && $(pbpaste) = "$(shape)" ]]'
printf 'look https://blot.ubali.dev/#tiger+bunny+dragon+bee' | pbcopy; click paste 1.5; shot 46-pasted
ok "a link can be pasted" '[ "$(shape)" = tiger+bunny+dragon+bee ]'
printf 'fox+owl+cat+panda' | pbcopy; event 'keystroke "v" using command down'; sleep 1.5; ok "Command V pastes too" '[ "$(shape)" = fox+owl+cat+panda ]'
echo hello | pbcopy; click paste .7; shot 47-no-recipe; ok "it leaves him alone if there is no recipe" '[ "$(shape)" = fox+owl+cat+panda ]'
echo "on the table $(ax "get description of buttons of $table")"
after="(first button of $table whose description is \"Tail after\")"
seen=$(where "more 2") heard=$(middle "$after"); echo "the arrow is at $seen and VoiceOver looks at $heard"
ok "and in the mixer" 'near "$seen" "$heard"'
ax "perform action \"AXPress\" of $after"; sleep 1.5
ok "VoiceOver can change a part" '[[ $(shape) == fox+owl+*+panda && $(shape) != fox+owl+cat+panda ]]'; shape
event 'key code 48'; event 'key code 48'; sleep .4; shot 48-tabbed; busy "The mixer" 4

echo "-- Dark"
event 'tell appearance preferences to set dark mode to true'; sleep 2.5; shot 50-dark-mixer; ok "it goes dark" '[[ $(now) == *"dark true"* ]]'
event 'key code 53'; sleep 1; shot 51-dark-everyone; say "chooser show Peacock" 1; shot 52-dark-further
say "chooser sharp 2" 2.5; say "chooser photo $out/53-sharp-dark.png" 1
event 'tell appearance preferences to set dark mode to false'; sleep 2.5; ok "and light again" '[[ $(now) == *"dark false"* ]]'
say "chooser sharp 2" 2.5; say "chooser photo $out/54-sharp-light.png" 1
say "chooser press mix" 2; say "chooser photo $out/55-sharp-mixer.png" 1; say "chooser sharp 1" .3
say "chooser size 540 430" 1.5; shot 56-small-mixer; say "chooser press back" 1.5; shot 57-small-everyone
say "chooser size 1000 600" 1.5; shot 58-wide; say "chooser size 720 480"

echo "-- Away with it"
event 'keystroke "w" using command down'; sleep 1; ok "Command W closes it" '[[ $(now) == "chooser is closed" ]]'; shot 60-closed
busy "Closed again" 5
menu 61-menu-again; shot 62-mixed-again
ok "it opens on the mixer, with the keyboard" '[[ $(now) == *"page Mix"*"key true active true"* ]]'
"$hands" move 5 400; event 'key code 53'; sleep 5; busy "Open with the same creature and left alone" 5
open -a Finder; sleep 1.5; shot 63-behind; ok "the keyboard is somewhere else" '[[ $(now) == *"key false active false"* ]]'
menu 64-menu-behind; shot 65-in-front; ok "asking again brings it back" '[[ $(now) == *"page All"*"key true active true"* ]]'
event 'key code 53'; sleep 1; ok "Escape closes it" '[[ $(now) == "chooser is closed" ]]'
say "pick 40" 1.5; shot 66-nobody-asked; echo "without a hand $(now)"
cat "$play/settings.txt"
ask -e 'tell application "BlotTest" to quit' || pkill -x BlotTest
ended=yes
[ "$fails" = 0 ]
