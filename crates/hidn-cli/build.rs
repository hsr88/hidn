fn main() {
    // Keep the standalone CLI usable on Windows without the VC++ Redistributable.
    static_vcruntime::metabuild();
    println!("cargo:rerun-if-changed=build.rs");
}
