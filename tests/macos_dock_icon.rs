//! A main-thread AppKit regression. It runs in its own temporary app bundle,
//! uses an invisible test window, starts no audio, and never changes system preferences.
#[cfg(target_os = "macos")]
#[allow(dead_code, unused_imports)]
#[path = "../src/icons.rs"]
mod icons;
#[cfg(target_os = "macos")]
#[path = "../src/app_icon/macos.rs"]
mod macos;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../src/ui/window.rs"]
mod window;

#[cfg(target_os = "macos")]
fn main() {
    use std::{
        fs,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    if std::env::args().any(|arg| arg == "--native-probe") {
        probe();
        tray_visibility_probe();
        return;
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let generated = std::path::Path::new(env!("MIC_FILTER_ICON_DIR"));
    let catalog = Command::new("bash")
        .arg(root.join("scripts/compile-macos-icons.sh"))
        .arg(generated)
        .status()
        .expect("compile generated native catalog with Xcode 26+");
    assert!(catalog.success(), "compile generated native catalog");
    let scratch = root.join("target/icon-native-tests").join(format!(
        "{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let bundle = scratch.join("IconProbe.app/Contents");
    fs::create_dir_all(bundle.join("MacOS")).unwrap();
    fs::create_dir_all(bundle.join("Resources")).unwrap();
    fs::copy(
        std::env::current_exe().unwrap(),
        bundle.join("MacOS/IconProbe"),
    )
    .unwrap();
    fs::copy(
        generated.join("macos/catalog/Assets.car"),
        bundle.join("Resources/Assets.car"),
    )
    .unwrap();
    fs::copy(
        generated.join("app/mic-processor.icns"),
        bundle.join("Resources/mic-processor.icns"),
    )
    .unwrap();
    fs::write(
        bundle.join("Info.plist"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>IconProbe</string>
<key>CFBundleIdentifier</key><string>com.mic-processor.icon-regression</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>mic-processor.icns</string>
<key>CFBundleIconName</key><string>MicProcessor</string>
<key>LSUIElement</key><true/>
</dict></plist>"#,
    )
    .unwrap();
    let signed = Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(bundle.parent().unwrap())
        .status()
        .unwrap();
    assert!(signed.success(), "sign native test bundle");
    let result = Command::new(bundle.join("MacOS/IconProbe"))
        .arg("--native-probe")
        .status()
        .unwrap();
    assert!(
        result.success(),
        "bundled native Dock-icon regression failed ({result}); fixture: {}",
        scratch.display()
    );
    fs::remove_dir_all(scratch).unwrap();
    println!(
        "Native Dock regressions passed: appearance, hide to menu bar, and restore; system settings unchanged."
    );
}

#[cfg(target_os = "macos")]
fn probe() {
    use icons::{AppAppearance, app_png};
    use objc2::ClassType;
    use objc2_app_kit::{
        NSAppearance, NSApplication, NSBitmapImageFileType, NSBitmapImageRep, NSImage,
    };
    use objc2_foundation::{MainThreadMarker, NSData, NSDictionary, NSString};

    let marker = MainThreadMarker::new().expect("native test must run on main thread");
    let app = NSApplication::sharedApplication(marker);
    let sentinel = NSImage::initWithData(
        NSImage::alloc(),
        &NSData::with_bytes(app_png(AppAppearance::Light)),
    )
    .unwrap();
    // SAFETY: only this test process's application icon is changed.
    unsafe {
        app.setApplicationIconImage(Some(&sentinel));
    }
    let mut icons = macos::NativeIcons::new().unwrap();
    println!("Initial application appearance: {:?}", icons.appearance());
    for (appearance, name, dark) in [
        (AppAppearance::Dark, "NSAppearanceNameDarkAqua", true),
        (AppAppearance::Light, "NSAppearanceNameAqua", false),
        (AppAppearance::Dark, "NSAppearanceNameDarkAqua", true),
    ] {
        let style = NSAppearance::appearanceNamed(&NSString::from_str(name)).unwrap();
        app.setAppearance(Some(&style));
        icons.apply(appearance).unwrap();
        // SAFETY: native image data is read back on the AppKit main thread.
        let png = unsafe {
            let image = app
                .applicationIconImage()
                .expect("Dock icon must be installed");
            let tiff = image.TIFFRepresentation().unwrap();
            let bitmap = NSBitmapImageRep::initWithData(NSBitmapImageRep::alloc(), &tiff).unwrap();
            bitmap
                .representationUsingType_properties(
                    NSBitmapImageFileType::PNG,
                    &NSDictionary::new(),
                )
                .unwrap()
        };
        let pixels = image::load_from_memory(png.bytes()).unwrap().into_rgba8();
        let rim = pixels
            .get_pixel(pixels.width() / 2, pixels.height() * 40 / 256)
            .0;
        assert_eq!(
            rim[0] < 100,
            dark,
            "Dock housing must reflect actual application appearance: {name}, got {rim:?}"
        );
        assert_eq!(icons.appearance(), Some(appearance));
    }
}

#[cfg(target_os = "macos")]
fn tray_visibility_probe() {
    use eframe::egui::{self, ViewportCommand, ViewportEvent, ViewportId};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy as Policy, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{MainThreadMarker, NSDate, NSRunLoop, NSSize};

    let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    // SAFETY: initialize the fixture's AppKit event handling on the main thread.
    unsafe { app.finishLaunching() };
    let ctx = egui::Context::default();
    let policy = || {
        // SAFETY: read-only query on the AppKit main thread.
        unsafe { app.activationPolicy() }
    };
    assert!(app.setActivationPolicy(Policy::Regular));
    let mut window = window::WindowState::new(true, false);
    // Use a hidden native window: eframe 0.29 leaves its Mac minimize flag stale.
    // SAFETY: this fixture owns the window and runs entirely on AppKit's main thread.
    let native = unsafe {
        let native = NSWindow::new(MainThreadMarker::new().unwrap());
        native.setReleasedWhenClosed(false);
        native.setStyleMask(NSWindowStyleMask::Titled | NSWindowStyleMask::Miniaturizable);
        native.setContentSize(NSSize::new(64.0, 64.0));
        native.setAlphaValue(0.0);
        native.orderFront(None);
        native.miniaturize(None);
        native
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !native.isMiniaturized() && std::time::Instant::now() < deadline {
        // SAFETY: process only this fixture's main-thread AppKit events.
        unsafe {
            NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01))
        };
    }
    assert!(native.isMiniaturized());
    let hidden = ctx.run(Default::default(), |ctx| window.update(ctx, false));
    assert_eq!(
        policy(),
        Policy::Accessory,
        "Minimize must remove the running app from the Dock"
    );
    assert!(
        hidden.viewport_output[&ViewportId::ROOT]
            .commands
            .contains(&ViewportCommand::Visible(false))
    );
    // SAFETY: the fixture still owns this main-thread window.
    unsafe { native.deminiaturize(None) };
    let shown = ctx.run(Default::default(), |ctx| window.show(ctx));
    assert_eq!(
        policy(),
        Policy::Regular,
        "Open settings must restore the Dock"
    );
    let commands = &shown.viewport_output[&ViewportId::ROOT].commands;
    assert!(commands.contains(&ViewportCommand::Visible(true)));
    assert!(commands.contains(&ViewportCommand::Focus));

    let mut close = egui::RawInput::default();
    close
        .viewports
        .get_mut(&ViewportId::ROOT)
        .unwrap()
        .events
        .push(ViewportEvent::Close);
    let _ = ctx.run(close, |ctx| window.update(ctx, false));
    assert_eq!(
        policy(),
        Policy::Accessory,
        "Close must also hide to the menu bar"
    );
    let _ = ctx.run(Default::default(), |ctx| window.show(ctx));

    let mut startup = window::WindowState::new(true, true);
    let _ = ctx.run(Default::default(), |ctx| startup.update(ctx, false));
    assert_eq!(
        policy(),
        Policy::Accessory,
        "Start hidden must omit the Dock icon"
    );
    let _ = ctx.run(Default::default(), |ctx| startup.show(ctx));
    assert_eq!(policy(), Policy::Regular);

    let mut unavailable = window::WindowState::new(false, true);
    let _ = ctx.run(Default::default(), |ctx| {
        unavailable.hide(ctx);
        unavailable.update(ctx, false);
    });
    assert_eq!(
        policy(),
        Policy::Regular,
        "Unavailable tray must keep the Dock accessible"
    );
    native.close();
}

#[cfg(not(target_os = "macos"))]
fn main() {}
