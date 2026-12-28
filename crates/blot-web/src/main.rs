//! Builds the playground, a single page that opens with a double click, and the
//! website in `out/site`.
//!
//! Run `cargo run -p blot-web` and open `out/playground.html`. The first time,
//! run `rustup target add wasm32-unknown-unknown`.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::process::{exit, Command};

const TARGET: &str = "wasm32-unknown-unknown";

fn main() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = here.join("../..");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let built = Command::new(cargo)
        .current_dir(&root)
        .args(["rustc", "--release", "-p", "blot-web", "--lib", "--target", TARGET])
        .args(["--target-dir", "target", "--", "-C", "target-feature=+simd128"])
        .status();
    if !built.is_ok_and(|s| s.success()) {
        eprintln!("The WebAssembly build failed. Is the target installed? Try rustup target add {TARGET}");
        exit(1);
    }
    let wasm = fs::read(root.join("target").join(TARGET).join("release/playground.wasm")).expect("the built module");
    let read = |name: &str| fs::read_to_string(here.join("page").join(name)).expect(name);
    // The page is one file, so it carries its fonts along.
    let style = ["bagel-fat-one", "atkinson-next", "blot-hand"].iter().fold(read("style.css"), |style, font| {
        let file = format!("fonts/{font}.woff2");
        let bytes = fs::read(root.join("site").join(&file)).expect(&file);
        style.replace(&file, &format!("data:font/woff2;base64,{}", base64(&bytes)))
    });
    let page = read("index.html")
        .replace("/* style */", &style)
        .replace("/* script */", &read("script.js"))
        .replace("WASM_GOES_HERE", &base64(&wasm));
    let out = root.join("out");
    fs::create_dir_all(&out).expect("the out folder");
    let to = out.join("playground.html");
    fs::write(&to, &page).expect("writing the page");
    println!("Built out/playground.html, {} KB", page.len() / 1024);

    let site = out.join("site");
    let _ = fs::remove_dir_all(&site);
    copy(&root.join("site"), &site);
    fs::create_dir_all(site.join("play")).expect("the playground folder");
    fs::write(site.join("play/index.html"), &page).expect("writing the playground");
    fs::write(site.join("blot.wasm"), &wasm).expect("writing the module");
    stamp(&site);
    println!("Built out/site");
}

/// Browsers keep files for a while. Naming the version with each one means nobody
/// ever sees a new page with old styles.
fn stamp(site: &Path) {
    const KEPT: [&str; 4] = ["style.css", "site.js", "heap.js", "blot.wasm"];
    let mut sum = DefaultHasher::new();
    for name in KEPT {
        fs::read(site.join(name)).expect(name).hash(&mut sum);
    }
    let version = format!("{:08x}", sum.finish() as u32);
    for name in ["index.html", "site.js"] {
        let mut text = fs::read_to_string(site.join(name)).expect(name);
        for kept in KEPT {
            for quote in ['"', '\''] {
                text = text.replace(&format!("{kept}{quote}"), &format!("{kept}?v={version}{quote}"));
            }
        }
        fs::write(site.join(name), text).expect(name);
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a folder for the site");
    for e in fs::read_dir(from).expect("the site folder").flatten() {
        let there = to.join(e.file_name());
        if e.path().is_dir() {
            copy(&e.path(), &there);
        } else {
            fs::copy(e.path(), there).expect("copying the site");
        }
    }
}

fn base64(bytes: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for three in bytes.chunks(3) {
        let n = (0..3).fold(0u32, |n, i| n << 8 | *three.get(i).unwrap_or(&0) as u32);
        for i in 0..4 {
            let keep = i <= three.len();
            out.push(if keep { SET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}
