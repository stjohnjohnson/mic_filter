//! Main-thread, read-only coverage of the ServiceManagement bridge. Never
//! registers a login item, starts audio, opens a window or changes preferences.
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../src/startup.rs"]
mod startup;

#[cfg(target_os = "macos")]
fn main() {
    use std::{
        fs,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };

    if std::env::args().any(|arg| arg == "--bundled-probe") {
        let first = startup::status().expect("read native login item status from a signed bundle");
        assert_eq!(startup::status().unwrap(), first);
        println!("Read native login item status twice without registration changes: {first:?}");
        return;
    }

    let unavailable = startup::status().unwrap_err().to_string();
    if unavailable.contains("macOS 13") {
        println!("Skipped native startup query: {unavailable}");
        return;
    }
    assert!(
        unavailable.contains("packaged Mic Processor.app"),
        "{unavailable}"
    );

    let scratch = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/startup-native-tests")
        .join(format!(
            "{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    let bundle = scratch.join("Mic Processor.app/Contents");
    fs::create_dir_all(bundle.join("MacOS")).unwrap();
    let executable = bundle.join("MacOS/mic_filter");
    fs::copy(std::env::current_exe().unwrap(), &executable).unwrap();
    fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/macos/Info.plist"),
        bundle.join("Info.plist"),
    )
    .unwrap();
    assert!(
        Command::new("codesign")
            .args(["--force", "--sign", "-"])
            .arg(bundle.parent().unwrap())
            .status()
            .unwrap()
            .success()
    );
    let result = Command::new(&executable)
        .arg("--bundled-probe")
        .status()
        .unwrap();
    fs::remove_dir_all(scratch).unwrap();
    assert!(result.success(), "read-only startup probe failed: {result}");
}

#[cfg(not(target_os = "macos"))]
fn main() {}
