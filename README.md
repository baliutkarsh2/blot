# Blot

A small creature that lives on your screen, on top of whatever you are doing. It walks along the edges of your windows, falls when you close one, and naps on your terminal.

Drag a file onto it and it eats the file. That only moves the file to the Recycle Bin, so you can always get it back. Click its belly within ten seconds and it hands the file straight back.

Blot starts out as a drop of ink. Ink can be drawn as anything, so it can also turn into a cat, a tiger, a unicorn, a robot and many others. It stays the same pet with the same memories whichever shape it wears.

## Living with it

Stroke it with the mouse and it is happy. Do that right after a trick, three times, and it learns the trick. You can also pick it up and throw it.

Right click it to choose another shape, get an older meal back, turn on calm mode or sound, or make it start with Windows. Press Ctrl+Alt+B to save its last fifteen seconds as a clip in your Pictures folder.

## What it will never do

It touches only the files you drop on it. It never moves your mouse or your windows, never takes the keyboard and never goes online. It knows that you are typing but never what you type.

## Building it

You need Rust and the Visual Studio build tools on Windows 11.

```
cargo run --release -p blot-win
```

## How the code is laid out

`blot-core` holds the creature itself, which means its body, its mind and the way it is drawn. It knows nothing about any operating system.

`blot-win` puts it on a Windows desktop.

`blot-mac` does the same for a Mac. It builds, but nobody has run it on one yet, and its own README lists what to try first.

`blot-web` makes a single web page with a pretend desktop where you can play with Blot. Run `cargo run --release -p blot-web` and open `out/playground.html`. It needs the `wasm32-unknown-unknown` target.

`blot-lab` draws sheets of poses and shapes so the art can be judged by eye. Try `cargo run --release -p blot-lab -- shapes` and look in the `out` folder.

To add a shape, write a few lines in `crates/blot-core/src/shapes.rs`.
