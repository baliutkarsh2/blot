# Helping with Blot

Thank you for wanting to help. Bug reports, small fixes and new creatures are all welcome.

## Adding a creature

A creature is a few lines in `crates/blot-core/src/shapes.rs`. You pick a colour and then add ears, a tail, a pattern and so on. Look at one that is close to what you want and start from there. All the parts you can use are in `shape.rs` and `sail.rs` next to it.

Draw it and have a look at it with this command, using your creature's name.

```
cargo run --release -p blot-lab -- shapes Puppy
```

The picture lands in `out/moments.png` and shows your creature walking, eating, asleep, falling and flat as a puddle. Run the same command without a name to see it next to all the others.

A good creature passes these tests.

* You can tell what it is at a glance when it is as small as it will be on screen.
* It looks right on a light background and on a dark one.
* It still looks like itself from the side and from behind.
* It has a shape of its own and is not just another one in a new colour.

## Every design must be your own

Please invent your creature yourself. Real animals and old folk tales are fine to start from. Nothing may copy or closely resemble a character from a game, a film, a show, a book or a brand, and that includes its name. We have to turn those down however lovely they are.

## Changing the code

Run the tests before you send anything.

```
cargo test --release -p blot-core
```

On Windows, run them for `blot-win` as well. Some of those tests put small files of their own in the Recycle Bin and take them out again.

Keep the code short and easy to read. If you change how something looks or moves, add a picture from before and after.

Blot makes a few promises to the people it lives with, and no change may break them. It touches only the files dropped on it, it puts them in the bin and never deletes them for good, it never takes over the mouse or the keyboard, and it never goes online.

By sending a change you agree that it can be shared under the MIT licence that Blot uses.
