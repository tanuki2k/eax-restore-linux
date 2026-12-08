use std::process::Command;

fn main() {
    // A build CI didn't number still says which commit it's near. Kept apart
    // from EAX_GUI_BUILD, which also switches the update check on.
    let commits = Command::new("git")
        .args(["rev-list", "--count", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success());
    if let Some(out) = commits {
        let count = String::from_utf8_lossy(&out.stdout);
        println!("cargo:rustc-env=EAX_GUI_COMMITS={}", count.trim());
    }
    // Git appends to this on every commit and checkout.
    println!("cargo:rerun-if-changed=../../.git/logs/HEAD");
    println!("cargo:rerun-if-env-changed=EAX_GUI_BUILD");
    tauri_build::build()
}
