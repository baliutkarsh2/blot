mod sheet;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("sheet") => sheet::run(&args[1..]),
        Some("clip") => sheet::clip(args.get(1).map_or("out", |s| s)),
        Some("sounds") => sheet::sounds(args.get(1).map_or("out", |s| s)),
        Some("speed") => sheet::speed(),
        _ => eprintln!("usage: blot-lab sheet <name|all> [folder] | clip [folder] | sounds [folder] | speed"),
    }
}
