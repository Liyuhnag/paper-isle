fn main() {
    if std::env::var_os("CARGO_FEATURE_SMOKE").is_some() {
        println!("cargo:rerun-if-changed=mac/Smoke.m");
        cc::Build::new()
            .file("mac/Smoke.m")
            .flag("-fobjc-arc")
            .compile("smoke");
    }
    println!("cargo:rerun-if-changed=mac/Reader.m");
    println!("cargo:rerun-if-changed=mac/Editor.m");
    println!("cargo:rerun-if-changed=mac/Book.m");
    println!("cargo:rerun-if-changed=mac/References.h");
    println!("cargo:rerun-if-changed=mac/References.m");
    cc::Build::new()
        .file("mac/Reader.m")
        .file("mac/Editor.m")
        .file("mac/Book.m")
        .file("mac/References.m")
        .flag("-fobjc-arc")
        .compile("paper_reader");
    println!("cargo:rustc-link-lib=framework=PDFKit");
}
