fn main() {
    println!("cargo::rustc-check-cfg=cfg(local_test_harness)");
    println!("cargo::rerun-if-changed=src/testing.rs");
    if std::path::Path::new("src/testing.rs").is_file() {
        println!("cargo::rustc-cfg=local_test_harness");
    }
    println!("cargo::rerun-if-changed=database/migrations");
    println!("cargo::rerun-if-changed=database/schema");
}
