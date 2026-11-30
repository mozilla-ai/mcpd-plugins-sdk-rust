use std::env;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=proto/plugin.proto");
    println!("cargo:rerun-if-env-changed=FORCE_CODEGEN");

    let proto_path = PathBuf::from("proto/plugin.proto");
    let generated_file = PathBuf::from("src/generated/mozilla.mcpd.plugins.v1.rs");

    // Codegen is opt-in so an ordinary build needs no protoc.
    // NOTE: Cargo re-runs this script only when a declared input changes, so
    // setting FORCE_CODEGEN to an unchanged value does not regenerate.
    let force_codegen = env::var("FORCE_CODEGEN").is_ok();
    if !force_codegen && generated_file.exists() {
        eprintln!("Using existing generated code");
        return Ok(());
    }

    if !proto_path.exists() {
        return Err("proto/plugin.proto is missing; restore it before generating code".into());
    }

    let out_dir = PathBuf::from("src/generated");
    std::fs::create_dir_all(&out_dir)?;

    eprintln!("Generating Rust code from protobuf...");
    tonic_build::configure()
        .build_server(true)
        .build_client(false)
        .out_dir(&out_dir)
        .compile_protos(&["proto/plugin.proto"], &["proto"])?;

    Ok(())
}
