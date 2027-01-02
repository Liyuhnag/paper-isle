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
    println!("cargo:rerun-if-changed=mac/Writing.h");
    println!("cargo:rerun-if-changed=mac/ReadingMarks.h");
    cc::Build::new()
        .file("mac/Reader.m")
        .file("mac/Editor.m")
        .file("mac/Book.m")
        .flag("-fobjc-arc")
        .compile("paper_reader");
    println!("cargo:rustc-link-lib=framework=CoreText");
    println!("cargo:rustc-link-lib=framework=PDFKit");
}
