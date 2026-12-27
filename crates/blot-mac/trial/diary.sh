#!/bin/bash
# Reads his diary and puts some music on. trial.sh starts it near its end.
#
#   diary.sh BlotTest.app out hands
set -uo pipefail
app=$1 out=$2 hands=$3
here=$(cd "$(dirname "$0")" && pwd)
bin=$(mktemp -d); tunes=$bin/tunes
swiftc -O -suppress-warnings "$here/tunes.swift" -o "$tunes"
t() { printf '\n-- %s (%ss)\n' "$1" "$SECONDS"; }
ask() { perl -e 'alarm 8; exec @ARGV' osascript "$@"; }
key() { ask -e "tell application \"System Events\" to key code $1" >/dev/null; sleep "${2:-.5}"; }
shot() { screencapture -x "$out/$1.png" || echo "no picture of $1"; }
play=$(mktemp -d)/play; mkdir -p "$play"
say() { printf '%s\n' "$1" > "$play/o"; mv "$play/o" "$play/orders.txt"; sleep "${2:-.6}"; }
now() { grep '^now' "$play/log.txt" | tail -1; }
act() { now | sed -E 's/.* act (.*) undo.* (music .*)/\1, \2/'; }
book() { say book .5; grep '^book' "$play/log.txt" | tail -1; }
# Puts him in the mood until he dances, for as long as it takes him to get back from a walk.
dances() { local n; for n in 1 2 3 4 5 6 7 8; do act | grep -q '^Dance' && break; say mood 1.8; done; act; }
ears() { say ears; grep '^ears' "$play/log.txt" | tail -1; }
dark() { ask -e "tell application \"System Events\" to tell appearance preferences to set dark mode to $1"; sleep 1.5; }
wait_for() { local n=0; until eval "$2"; do sleep .25; n=$((n + 1)); [ $n -lt $(($1 * 4)) ] || return 1; done; }
tall=$("$hands" screens | head -1 | sed -E 's/^\(([^)]*)\).*/\1/' | awk -F', ' '{ print int($4) }')
# A click in the open book, this far from its left side and up from its bottom.
tap() {
    local x y
    read -r x y <<< "$(book | sed -E 's/.* at (-?[0-9]+) (-?[0-9]+) .*/\1 \2/')"
    "$hands" click $((x + $1)) $((tall - y - $2)); sleep "${3:-.6}"
}

t "A diary with a few days in it"
today=$(($(date +%s) / 86400))
page() { printf 'page\t%s\t%s\t%s\t%s\t%s\t0 0\t%s\n' $((today - $1)) "$2" "$3" "$4" "$5" "$6"; }
{
    printf 'blot diary 1\nname\tPip\ndays\t%s\t%s\t%s\tall\n' $((today - 40)) "$today" "$today"
    page 8 Blot lively 0.7 "0 3 1 0" "You pulled me off the floor and let go. I'd like to do that again, but higher. Then I walked along your window for a while."
    page 7 Tiger asleep 0.6 "1 0 0 3" "I slept on a black window. It was warm. Then I slept on the other one, to compare."
    page 6 Giraffe full 0.8 "7 2 0 1" "Seven files today. The last one was a whole folder and I'm not going to lie, it was a lot. I can still feel the corners. I gave one back because you asked nicely, and then you fed it to me again, so I don't know what that was about."
    page 5 Crab cross 0.3 "0 0 6 0" "I fell off six things today. The window closed. I was on it. Nobody said sorry."
    page 4 Owl loved 0.9 "2 14 0 0" "You petted me fourteen times. I counted. My favourite one was number nine."
    page 3 Ghost sly 0.6 "0 1 0 1" "I hid behind your window and looked over the top. You didn't notice. Well, maybe you did."
    page 2 Peacock proud 0.8 "1 4 0 0" "I can juggle now! I practised where you couldn't see it. Three drops of ink, both hands."
    page 1 Blot party 1.0 "3 5 1 0" "It was a party and it was for me. There was paper everywhere. I ate some of it."
} > "$play/diary.txt"
open -n --env BLOT_HOME="$play" "$app"
wait_for 15 "grep -q 'act Rest' '$play/log.txt' 2>/dev/null"
cp "$play/diary.txt" "$out/diary.txt"

t "Opening it, and turning pages with the keyboard"
say "pick 8" 1.5; book; shot 30-today
key 123 .1; shot 31-turning; sleep .8; book; shot 31-party
key 123 1; key 123 1; shot 31-ghost; key 116; book; key 124; key 121; book
key 115 1; book; shot 31-first; key 119; book
t "Turning them with the mouse and two fingers"
tap 54 30 .9; book; shot 32-earlier; tap 54 30; tap 131 30; book
"$tunes" swipe 160 0; sleep .5; book; "$tunes" swipe -160 0; sleep .5; book; "$tunes" swipe 10 -300; sleep .4; echo "scrolled down, $(book)"
tap 276 70 .45; shot 32-poked

t "What VoiceOver finds"
ask -e "tell application \"System Events\" to tell process \"$(basename "$app" .app)\" to get {role, title, value, enabled} of UI elements of (first window whose name contains \"diary\")"

t "Saving a page"
key 115; key 124; key 124 1; shot 33-long
ask -e 'tell application "System Events" to keystroke "s" using command down' >/dev/null; sleep 1.5; book; shot 33-saved
ls -la "$play/clips"; cp "$play/clips"/Diary*.png "$out/33-the-picture.png"; sips -g pixelWidth -g pixelHeight -g space -g profile "$out/33-the-picture.png" | tail -4
tap 356 30 3; shot 33-shown-in-finder; ask -e 'tell application "Finder" to close every window' >/dev/null
ask -e 'tell application "Finder" to activate' >/dev/null; sleep .7; echo "another app in front, $(book)"; tap 200 300; book

t "Dark mode"
dark true; book; shot 34-dark-long; key 119 1; shot 34-dark-today; key 123 1; shot 34-dark-party; key 116 .8; key 116 .8; key 116 .8; shot 34-dark-owl
say "sharp 2" 1; book; shot 34-dark-owl-twice-as-sharp; key 116 .6
tap 356 30 1.5; cp "$play/clips"/Diary*.png "$bin/"; ls -t "$play/clips" | head -1; cp "$play/clips/$(ls -t "$play/clips" | head -1)" "$out/34-the-dark-picture.png"
dark false; book; shot 35-light-crab; say sharp .5; book

t "A name"
key 120; book; shot 36-asking; ask -e 'tell application "System Events" to keystroke "Sir Pudding"' >/dev/null; sleep .4; shot 36-typed
key 53; book; tap 237 30; ask -e 'tell application "System Events" to keystroke "Sir Pudding"' >/dev/null
ask -e 'tell application "System Events" to keystroke "a" using command down' -e 'tell application "System Events" to keystroke "c" using command down' >/dev/null; sleep .3; echo "copied $(pbpaste)"
key 36 1.8; book; shot 36-renamed; sed -n 2p "$play/diary.txt"
say "name Pip" 1.5; book

t "What it costs"
pid=$(pgrep -x "$(basename "$app" .app)")
cost() { local a b; a=$(ps -o time= -p "$pid"); sleep 6; b=$(ps -o time= -p "$pid"); echo "$1, processor time $a to $b in 6 s, memory $(ps -o rss= -p "$pid") KB"; }
book; cost "The book is open"; book; sample "$pid" 3 -mayDie -file "$out/diary-sample.txt" >/dev/null 2>&1
"$hands" window 0 24 1024 740 Cover >/dev/null 2>&1 & cover=$!
sleep 2; book; sleep 2; echo "two seconds later, $(book)"; kill $cover; sleep 1; book; tap 200 300; key 124
ask -e 'tell application "System Events" to keystroke "w" using command down' >/dev/null; sleep .8; echo "after Command W, $(book)"
"$hands" windows "$(basename "$app" .app)"; cost "It is closed"; footprint -p "$pid" 2>/dev/null | grep -m1 -i footprint

t "From his menu, and closed with Escape"
read -r _ x y _ <<< "$(now)"; "$hands" move "$x" "$y"; sleep .4; "$hands" right "$x" "$y"; sleep .8
ask -e 'tell application "System Events" to keystroke "read"' >/dev/null; sleep .4; shot 37-menu; key 36 1.5; book; shot 37-from-the-menu
ask -e 'tell application "System Events" to get name of first process whose frontmost is true'
key 53 .8; echo "after Escape, $(book)"; ask -e 'tell application "System Events" to get name of first process whose frontmost is true'

t "On a smaller screen"
"$hands" mode 7 & small=$!
sleep 2.5; say "pick 8" 1.8; book; shot 37-small-screen; key 53 .5; wait $small; sleep 1; "$hands" screens

t "Music"
system_profiler SPAudioDataType | grep -vE '^$'
"$hands" move 100 100
ears; say mood 2; echo "nothing plays, $(act)"
"$tunes" say com.apple.Music.playerInfo Playing; sleep 1; echo "Music says it plays, $(dances)"; shot 38-listens
sleep 4; echo "four seconds later, $(act)"; shot 38-dances; sleep .4; shot 38-dances-on
"$tunes" say com.apple.Music.playerInfo Paused; sleep 1; echo "Music says it paused, $(act)"; shot 38-huh; sleep 3; echo "and then, $(act)"
"$tunes" say com.spotify.client.PlaybackStateChanged Playing; sleep 1; echo "Spotify says it plays, $(dances)"
say "mic on" 2; echo "the microphone is on, $(act)"; say "mic off" 1; echo "and off again, $(dances)"
"$tunes" say com.spotify.client.PlaybackStateChanged Stopped; sleep 3; echo "Spotify stopped, $(act)"

t "A program that plays music and does not say so"
"$tunes" drum "$bin/drum.wav"; fake=$bin/Fake.app; mkdir -p "$fake/Contents/MacOS"; cp "$tunes" "$fake/Contents/MacOS/Fake"
cat > "$fake/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.swinsian.Swinsian</string><key>CFBundleExecutable</key><string>Fake</string>
<key>CFBundleName</key><string>Fake</string><key>CFBundlePackageType</key><string>APPL</string><key>LSUIElement</key><true/></dict></plist>
PLIST
codesign --force --sign - "$fake"; open -n "$fake" --args play "$bin/drum.wav"; sleep 4; ears; echo "it plays, $(dances)"; shot 38-dances-to-the-other; pkill -x Fake; sleep 3; echo "it is gone, $(act)"; ears
afplay "$bin/drum.wav" & drum=$!
sleep 4; ears; say mood 4; echo "something else plays, $(act)"; kill $drum

t "The real Music"
afconvert -f m4af -d aac "$bin/drum.wav" "$bin/drum.m4a" && open -g -a Music "$bin/drum.m4a"; sleep 9; shot 39-music
ears; dances
control() { ask -e "tell application \"System Events\" to tell process \"Music\" to click menu item \"$1\" of menu \"Controls\" of menu bar 1"; sleep 1.5; ears; act; }
control Pause; shot 39-music-paused; control Play; ask -e 'tell application "System Events" to tell process "Music" to click menu item "Quit Music" of menu "Music" of menu bar 1'; sleep 4; ears; act
pkill -x Music; sleep 1.5; echo "without Music"; ears

ask -e "tell application \"$(basename "$app" .app)\" to quit" >/dev/null || pkill -x "$(basename "$app" .app)"
sleep 1; cp "$play/log.txt" "$out/diary-log.txt"
kill $(jobs -p) 2>/dev/null
exit 0
