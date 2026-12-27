# Blot

[![Blot standing on the words of its own web page](site/card.png)](https://blot.ubali.dev/)

**[Download for Windows](https://github.com/baliutkarsh2/blot/releases/latest/download/Blot-Setup.exe)** or **[for Mac](https://github.com/baliutkarsh2/blot/releases/latest/download/Blot-Mac.dmg)**, or [meet it on its web page first](https://blot.ubali.dev/).

A small creature that lives on your screen, on top of whatever you are doing. It walks along the edges of your windows, falls when you close one, and naps on your terminal.

![A recording of a Mac. The window Blot stands on is closed, Blot falls onto the Dock, gets up and looks angry](assets/falls.gif)

Drag a file onto it and it eats the file. That only moves the file to the Recycle Bin, where it stays until you empty the bin. Click its belly within twenty seconds and it hands the file straight back. Anything that would not fit in the bin, or could not come back from it, Blot refuses to eat.

Blot starts out as a drop of ink. Ink can be drawn as anything, so it can also turn into a cat, a tiger, a unicorn, a robot and dozens of others. You can also mix your own, with the body of one, the head of another and the coat of a third. It stays the same pet with the same memories whichever shape it wears.

![All ninety shapes on one page, from cats and tigers to a robot, a lantern and a small comet](assets/everyone.jpg)

## Getting it

Download [Blot-Setup.exe](https://github.com/baliutkarsh2/blot/releases/latest/download/Blot-Setup.exe) and open it. It is made for Windows 11 and does not need an administrator. If you would rather not install anything, the [latest release](https://github.com/baliutkarsh2/blot/releases/latest) also has a zip that you can unpack and run.

Windows will warn you the first time, because Blot is new and does not have a paid signature. Press More info and then Run anyway. If you want to be sure of the file, compare it with the checksums on the release page. GitHub builds every release from the code you see here.

Blot wakes up with your computer. You can turn that off in its menu. To remove it, open Windows Settings, go to Apps and uninstall it there.

There is a Mac version too. Download [Blot-Mac.dmg](https://github.com/baliutkarsh2/blot/releases/latest/download/Blot-Mac.dmg), drag Blot into Applications and open it there. It needs macOS 14 or later. The Mac will stop it the first time, for the same reason. Press Done, open System Settings, go to Privacy & Security, scroll down and press Open Anyway. To get a newer one later, quit Blot first and then drag the new one in the same way.

It does everything there that it does on Windows, with one difference. It dances when Music, Spotify or another music program plays, but a Mac does not let it hear the beat without a permission, so it keeps a beat of its own.

## Living with it

Blot talks in a small bubble over its head. It tells you how to get a file back while there is still time, why it will not eat something, and now and then what is on its mind. A click on the bubble makes it go away, and Chatting in the menu turns the small talk off.

Stroke it with the mouse and it is happy. Do that right after a trick, three times, and it learns the trick. Every trick is in the menu too, if you would rather just ask. You can also pick it up and throw it.

It makes small noises, and goes quiet on its own while something uses your microphone.

It has a ball, which bounces off your real windows. When music plays it dances, and when you type it taps along. If you need to get something done, ask it to focus with you. It sits down with a pot of ink and drinks it slowly until the time is up.

It keeps a diary, one page a day, mostly about you. You can give it a name and it will use it there.

Right click it for all of that, and to choose another shape, get an older meal back, turn on calm mode, turn off the sound, or stop it from starting with Windows. Press Win+Shift+K to save its last fifteen seconds as a clip in your Pictures folder.

## What it will never do

It touches only the files you drop on it. It never moves your mouse or your windows, never takes the keyboard and never goes online. It knows that you are typing but never what you type, and it knows how loud the music is but never records it. The [privacy page](PRIVACY.md) says exactly what it notices and what it remembers.

## Building it

You need Rust and the Visual Studio build tools on Windows 11.

```
cargo run --release -p blot-win
```

## How the code is laid out

`blot-core` holds the creature itself, which means its body, its mind and the way it is drawn. It knows nothing about any operating system.

`blot-win` puts it on a Windows desktop.

`blot-mac` does the same for a Mac. It has been tried on the Macs that GitHub lends but not yet on many real ones, and its own README lists what to try first.

`blot-web` runs Blot in a browser. It makes a pretend desktop to play with and the web page in the `site` folder. Run `cargo run --release -p blot-web` and open `out/playground.html`. It needs the `wasm32-unknown-unknown` target.

`blot-lab` draws sheets of poses and shapes so the art can be judged by eye. Try `cargo run --release -p blot-lab -- shapes` and look in the `out` folder.

## Helping

New creatures and fixes are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to draw one, and [SECURITY.md](SECURITY.md) how to report something serious.

Blot is shared under the [MIT licence](LICENSE). [THIRD-PARTY.md](THIRD-PARTY.md) lists the work by others that it uses.
