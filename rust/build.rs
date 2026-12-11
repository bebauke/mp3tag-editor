fn main() {
    let configuration = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        .with_debug_info(true);
    slint_build::compile_with_config("ui/main.slint", configuration)
        .expect("failed to compile Slint UI");
    println!("cargo:rerun-if-changed=ui/main.slint");
}
