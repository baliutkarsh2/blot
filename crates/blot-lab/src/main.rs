mod icon;
mod blend;
mod cast;
mod company;
mod gaits;
mod play;
mod sheet;
mod stage;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("sheet") => sheet::run(&args[1..]),
        Some("clip") => sheet::clip(args.get(1).map_or("out", |s| s), args.get(2).map_or("Blot", |s| s)),
        Some("sounds") => sheet::sounds(args.get(1).map_or("out", |s| s)),
        Some("mix") => blend::run(&args[1..]),
        Some("shapes") => cast::run(&args[1..]),
        Some("gaits") => gaits::run(&args[1..]),
        Some("ball") => play::run(&args[1..]),
        Some("company") => company::run(&args[1..]),
        Some("speed") => sheet::speed(&args[1..]),
        Some("stage") => stage::run(),
        Some("icon") => icon::run(args.get(1).map_or("assets", |s| s)),
        _ => eprintln!("usage: blot-lab sheet <name|all> [folder] | clip [folder] [shape] | sounds [folder] | shapes [name ...] | mix <number|body|head|tail|coat> [name] | gaits <walk|turn|sleep|prints> [name ...] | company <dance|type|focus|cheer> [number] [name ...] | ball [look|bounce|play] [folder] | speed [name ...] | stage | icon [folder]"),
    }
}
