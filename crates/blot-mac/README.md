# Blot on the Mac

This was written on a Windows computer and tried on the Macs that GitHub lends. A script there opens the finished app, feeds it, closes windows under it and takes pictures. Nobody has lived with it on a Mac of their own yet, so the list below is still worth working through.

It needs macOS 14 or later and runs on Apple and Intel chips.

## Opening it the first time

Blot is not signed with a paid Apple account, so macOS stops it once. Drag it into Applications and try to open it. Press Done, and not Move to Trash. Then go to System Settings, open Privacy & Security, scroll down and press Open Anyway. Say yes once more and enter your password. That button stays for about an hour after you tried. [Apple explains it here](https://support.apple.com/en-us/102445).

## Building it

Install Rust and the Xcode command line tools, then run this from the project folder.

```
bash crates/blot-mac/bundle.sh
open target/Blot.app
```

To try it without touching its saved memories, give it a spare folder.

```
BLOT_HOME=/tmp/blot target/Blot.app/Contents/MacOS/Blot
```

This makes the disk image that people download, for both kinds of chip, and puts it in `out/Blot-Mac.dmg`.

```
bash crates/blot-mac/bundle.sh release
```

## Trying it on a spare Mac

`trial/trial.sh` does the round described above. It moves the real pointer and changes the screen, so never run it on a Mac you are using. Start it on GitHub with `gh workflow run check.yml` and look at the pictures it leaves behind.

## Try these with files you can afford to lose

Make a folder on the desktop with a few copies in it and use only those at first.

1. Drag a file onto Blot. It should open its mouth, eat the file, and the file should be in the Trash.
2. Click its belly within twenty seconds. The file should be back where it was. This is the test that matters most, because macOS guards the Trash. GitHub's Macs leave it open, so `trial/guard.sh` pretends that it is shut.
3. Feed it another file, wait two minutes and get that one back from the menu. macOS may ask whether Blot may control Finder. Say yes, and the file should come back. Then try it once more with no. The file should stay in the Trash and the menu should say so.
4. Eat a file from Downloads, one from Documents and one from iCloud Drive. macOS may ask for permission the first time. Then try one that iCloud Drive shows with a little cloud. Blot should refuse it, because it is not on the Mac.
5. Drop a folder. It should ask, and eat it only the second time.
6. Drop a locked file, an app from Applications, and a file from a network drive. It should refuse all three and leave them alone.
7. Eat a file from a USB stick and give it back.
8. Eat something, put another file with the same name in its place, then ask for it back. The returned file should get a number and nothing should be replaced.

## Check that it stays out of the way

1. Click and drag things right beside Blot and through the empty space around it. Everything should reach the app below.
2. Type in another app while Blot walks past. The keyboard should never leave that app.
3. Scroll with the pointer over Blot. The first movement may be lost and the rest should reach the page.
4. Open a film in full screen, then a presentation. Blot should be gone and come back afterwards.
5. Swipe to another desktop. Blot should come along and fall if its window stayed behind.
6. Open the menu from the menu bar and by right clicking Blot. Blot should keep moving behind it.

## Check that it looks right

1. Watch it walk along a window and look for shaking, mostly at the moments when the panel catches up with it.
2. Drag the window it stands on. It should ride along.
3. Close that window. It should fall at once.
4. Let it peek over the top of a window. Its body should be hidden behind that window.
5. Plug in a second screen, above and beside the first, with a different sharpness.
6. Look at the area under the menu bar and the notch. Blot should treat it as the ceiling.
7. Compare its colours with the pictures drawn by `blot-lab`.
8. Open Turn into something else, scroll, type a name and make a mix, once in light and once in dark mode. Then turn on VoiceOver and let it read a few creatures.

## Check the rest

1. Log out and in. Blot should be there without being asked. Turn off start at login in its menu, log out and in again, and it should stay away. Then do the same with the switch in System Settings.
2. Lock the screen, close the lid for a while and open it again. Blot should be where it was or drop in from above.
3. Log out while it eats a big handful of files. Everything that is in the Trash should be in its menu the next day.
4. Press Control Option B and look in the Blot folder inside Pictures.
5. Turn on the sound and pet it. Join a call and check that it goes quiet.
6. Open the app twice. The Blot that is already there should wave.
7. Play something in Music or Spotify and leave the computer alone for a minute. It should dance, and stop when you press pause. Join a call and it should stop as well.
8. Open its diary and turn the pages with the arrow keys and with two fingers. Save a page as a picture. Try it with a dark desktop too.
9. Watch Activity Monitor while it walks and while it sleeps. The goal is under one percent and close to nothing.

## What is not on the Mac yet

Blot dances here, but not on the beat. Hearing what a Mac plays needs the permission for recording sound, and Blot does not ask for that. It knows when Music, Spotify or another music program is playing and keeps a beat of its own. Music in a browser does not count, because it could just as well be a film or a call.

There are two reasons why the permission is not even offered. macOS never tells a program that the answer was no, it only hands over silence. And because Blot is not signed with a paid Apple account, macOS would most likely ask again after every update.

When the time to focus is over, Blot cheers and the menu says so. There is no notification.

## What it does without

It asks for almost no permissions, so there are things it cannot do. macOS itself may ask about your folders when you feed it a file from there, and about Finder when you want an older meal back.

macOS only tells apps with Accessibility access when a window moves. Blot looks for itself about four times a second, on every frame while you drag something, and on every frame at the one window it stands on.

Passing a scroll on to another app needs the same access. Blot steps aside for a second and a half instead.

It rests when the display sleeps, when the screen is locked and when another person logs in.

It learns that a key was pressed from a clock that macOS keeps for everyone. That clock says when and never which key.

It reads the name of the app that owns each window and never the title.

Files in Google Drive, Dropbox and similar folders are refused for now, because those services keep a bin of their own and Blot could not promise to bring the file back. Files that are only in iCloud and not on the Mac are refused as well.

macOS may refuse when Blot wants to take a file out of the Trash, even one it has put there. That is why a copy of the last meal waits in the Belly folder for a minute. On the disks that Macs use such a copy is made at once and takes no room. Other disks cannot do that, and there Blot goes without. For older meals it asks Finder, which may always open the Trash.

Names in the Trash are used again once it is emptied. Blot remembers when each file was made, so it never brings back a stranger with the same name.
