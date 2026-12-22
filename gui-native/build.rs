fn main() {
    // fluent-dark so the scrollbars and the like draw dark, as the web app's color-scheme does.
    slint_build::compile_with_config(
        "ui/app.slint",
        slint_build::CompilerConfiguration::new().with_style("fluent-dark".into()),
    )
    .expect("the Slint UI compiles");
}
