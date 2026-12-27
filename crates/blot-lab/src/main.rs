mod icon;
mod cast;
mod sheet;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("sheet") => sheet::run(&args[1..]),
        Some("clip") => sheet::clip(args.get(1).map_or("out", |s| s)),
        Some("sounds") => sheet::sounds(args.get(1).map_or("out", |s| s)),
        Some("shapes") => cast::run(&args[1..]),
        Some("speed") => sheet::speed(&args[1..]),
        Some("icon") => icon::run(args.get(1).map_or("assets", |s| s)),
        _ => eprintln!("usage: blot-lab sheet <name|all> [folder] | clip [folder] | sounds [folder] | shapes [name ...] | speed | icon [folder]"),
    }
}
