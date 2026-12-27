fn main() {
    // A build CI didn't number still says which commit it's near, as gui/src-tauri/build.rs does.
    let commits = std::process::Command::new("git")
        .args(["rev-list", "--count", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success());
    if let Some(out) = commits {
        println!(
            "cargo:rustc-env=EAX_GUI_COMMITS={}",
            String::from_utf8_lossy(&out.stdout).trim()
        );
    }
    // Git appends to this on every commit and checkout.
    println!("cargo:rerun-if-changed=../.git/logs/HEAD");
    println!("cargo:rerun-if-env-changed=EAX_GUI_BUILD");
    // This version's release notes for the Welcome dialog; nightlies have none, so the file is empty.
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let notes = std::fs::read_to_string(format!("../.github/release-notes/gui-v{version}.md"))
        .unwrap_or_default();
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    std::fs::write(std::path::Path::new(&out).join("notes.md"), notes)
        .expect("the notes file is written");
    println!("cargo:rerun-if-changed=../.github/release-notes");
    // fluent-dark so the scrollbars and the like draw dark, as the web app's color-scheme does.
    slint_build::compile_with_config(
        "ui/app.slint",
        slint_build::CompilerConfiguration::new()
            .with_style("fluent-dark".into())
            // Lets the tests find controls by what a screen reader would call them.
            .with_debug_info(std::env::var("PROFILE").is_ok_and(|p| p == "debug")),
    )
    .expect("the Slint UI compiles");
}
