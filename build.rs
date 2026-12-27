fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    println!("cargo:rerun-if-changed=assets/icon.ico");

    let icon = format!(
        "{}/assets/icon.ico",
        std::env::var("CARGO_MANIFEST_DIR").unwrap()
    );

    let mut res = winresource::WindowsResource::new();
    res.set_icon(&icon);
    res.set("ProductName", "S&F Scrapbook Helper");
    res.set("FileDescription", "S&F Scrapbook Helper");
    res.set("OriginalFilename", "sf-scrapbook-helper.exe");
    res.set("LegalCopyright", "MIT License");
    res.compile().expect("failed to compile Windows resources");
}
