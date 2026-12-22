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
    // fluent-dark so the scrollbars and the like draw dark, as the web app's color-scheme does.
    slint_build::compile_with_config(
        "ui/app.slint",
        slint_build::CompilerConfiguration::new().with_style("fluent-dark".into()),
    )
    .expect("the Slint UI compiles");
}
