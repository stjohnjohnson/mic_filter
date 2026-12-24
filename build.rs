use std::{env, error::Error, path::PathBuf};

#[path = "build/icons.rs"]
mod icons;

fn main() -> Result<(), Box<dyn Error>> {
    for input in [
        "build.rs",
        "build/icons.rs",
        "assets/icons/source",
        "packaging/macos/MicProcessor.icon/icon.json",
    ] {
        println!("cargo:rerun-if-changed={input}");
    }
    let root =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").ok_or("missing manifest directory")?);
    let output = PathBuf::from(env::var_os("OUT_DIR").ok_or("missing Cargo output directory")?)
        .join("icons");
    icons::generate(&root, &output)?;
    println!("cargo:rustc-env=MIC_FILTER_ICON_DIR={}", output.display());
    #[cfg(windows)]
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon(
                output
                    .join("app/mic-processor.ico")
                    .to_str()
                    .ok_or("invalid icon path")?,
            )
            .set_icon_with_id(
                output
                    .join("app/mic-processor-dark.ico")
                    .to_str()
                    .ok_or("invalid icon path")?,
                "2",
            )
            .compile()?;
    }
    Ok(())
}
