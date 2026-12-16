use std::env;
use std::path::PathBuf;

/// The single generated module that `src/lib.rs` includes.
const GENERATED_FILE: &str = "mozilla.mcpd.plugins.v1.rs";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=proto/plugin.proto");
    println!("cargo:rerun-if-env-changed=FORCE_CODEGEN");

    let proto_path = PathBuf::from("proto/plugin.proto");
    let out_dir = PathBuf::from("src/generated");
    let generated_file = out_dir.join(GENERATED_FILE);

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

    std::fs::create_dir_all(&out_dir)
        .map_err(|err| format!("cannot create {}: {err}", out_dir.display()))?;

    eprintln!("Generating Rust code from protobuf...");
    tonic_prost_build::configure()
        .build_server(true)
        .build_client(false)
        .out_dir(&out_dir)
        .compile_protos(&["proto/plugin.proto"], &["proto"])?;

    // NOTE: Generation names its output after the proto package, so a renamed
    // package writes a different file and leaves the committed one stale and
    // still compiled in. Exactly one generated module is included, so any
    // other output is unreachable.
    let mut produced: Vec<String> = std::fs::read_dir(&out_dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".rs"))
        .collect();
    produced.sort();

    if produced.len() != 1 || produced[0] != GENERATED_FILE {
        return Err(format!(
            "generation left [{}] in {} but {} is the only module included; check that the package declared in {} still matches it",
            produced.join(", "),
            out_dir.display(),
            GENERATED_FILE,
            proto_path.display()
        )
        .into());
    }

    Ok(())
}
