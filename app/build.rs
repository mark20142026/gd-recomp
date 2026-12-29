// The converted game is one static library, built by tools/build-mac.
fn main() {
    let r = std::fs::canonicalize("..").unwrap(); let lib = r.join("build/libgame.a");
    println!("cargo:rerun-if-changed={}", lib.display()); println!("cargo:rerun-if-changed=../runtime/native_asm.S");
    println!("cargo:rustc-link-arg={}", lib.display());
    for a in ["-Wl,-rpath,@executable_path/../Frameworks", "-Wl,-export_dynamic", "-lc++", "-lobjc", "-framework", "Cocoa", "-framework", "OpenGL"] { println!("cargo:rustc-link-arg={a}") }
}
