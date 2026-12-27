fn main() {
    #[cfg(target_os = "macos")]
    blot_mac::app::run();
    #[cfg(not(target_os = "macos"))]
    eprintln!("This is the Mac version of Blot. On Windows run the blot-win package instead.");
}
