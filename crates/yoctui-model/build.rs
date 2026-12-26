fn main() {
    println!("cargo:rerun-if-changed=native/terminal_scan.c");
    cc::Build::new()
        .file("native/terminal_scan.c")
        .compile("yoctui_terminal_scan");
}
