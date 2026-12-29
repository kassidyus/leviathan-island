fn main() {
    println!("cargo:rerun-if-env-changed=GITHUB_REPOSITORY");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let _ = embed_resource::compile("app.rc", embed_resource::NONE);
    }
}
