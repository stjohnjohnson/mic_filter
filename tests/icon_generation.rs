#[path = "../build/icons.rs"]
mod icons;

use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn transparent_edges_keep_their_foreground_color_when_downscaled() {
    let scratch = Scratch(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "icon-generation-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
    )));
    let root = &scratch.0;
    let source = root.join("assets/icons/source");
    fs::create_dir_all(&source).unwrap();
    let project = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for state in ["stopped", "muted", "running", "active"] {
        fs::copy(
            project.join(format!("assets/icons/source/{state}.svg")),
            source.join(format!("{state}.svg")),
        )
        .unwrap();
    }
    let config = root.join("packaging/macos/MicProcessor.icon");
    fs::create_dir_all(&config).unwrap();
    fs::copy(
        project.join("packaging/macos/MicProcessor.icon/icon.json"),
        config.join("icon.json"),
    )
    .unwrap();
    let master = image::RgbaImage::from_fn(64, 64, |x, y| {
        if (16..48).contains(&x) && (16..48).contains(&y) {
            image::Rgba([255, 255, 255, 255])
        } else {
            image::Rgba([0, 0, 0, 0])
        }
    });
    for theme in ["light", "dark"] {
        master
            .save(source.join(format!("app-{theme}.png")))
            .unwrap();
    }
    let output = root.join("generated");
    icons::generate(root, &output).unwrap();
    let icon = image::open(output.join("app/app-light-16.png"))
        .unwrap()
        .into_rgba8();
    let edges: Vec<_> = icon
        .pixels()
        .filter(|p| (16..240).contains(&p[3]))
        .collect();
    assert!(
        !edges.is_empty(),
        "fixture must exercise partially transparent pixels"
    );
    for pixel in edges {
        assert_eq!(
            &pixel.0[..3],
            &[255, 255, 255],
            "downscaling must keep white edges white"
        );
    }
}
