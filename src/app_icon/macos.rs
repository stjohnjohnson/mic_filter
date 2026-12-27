use crate::icons::{AppAppearance, app_png};
use anyhow::{Context, Result};
use objc2::{ClassType, rc::Retained};
use objc2_app_kit::{NSApplication, NSImage};
use objc2_foundation::{MainThreadMarker, NSArray, NSData, NSString};

pub(super) struct NativeIcons {
    images: [Retained<NSImage>; 2],
    appearances: Retained<NSArray<NSString>>,
}

impl NativeIcons {
    pub(super) fn new() -> Result<Self> {
        MainThreadMarker::new().context("app icon must initialize on the UI thread")?;
        let load = |appearance| {
            let data = NSData::from_vec(app_png(appearance).to_vec());
            NSImage::initWithData(NSImage::alloc(), &data).context("decode Dock icon")
        };
        Ok(Self {
            images: [load(AppAppearance::Light)?, load(AppAppearance::Dark)?],
            appearances: NSArray::from_id_slice(&[
                NSString::from_str("NSAppearanceNameAqua"),
                NSString::from_str("NSAppearanceNameDarkAqua"),
            ]),
        })
    }

    pub(super) fn appearance(&self) -> Option<AppAppearance> {
        let marker = MainThreadMarker::new()?;
        let app = NSApplication::sharedApplication(marker);
        let name = app
            .effectiveAppearance()
            .bestMatchFromAppearancesWithNames(&self.appearances)?;
        match name.to_string().as_str() {
            "NSAppearanceNameDarkAqua" => Some(AppAppearance::Dark),
            "NSAppearanceNameAqua" => Some(AppAppearance::Light),
            _ => None,
        }
    }

    pub(super) fn apply(&mut self, appearance: AppAppearance) -> Result<()> {
        let mtm = MainThreadMarker::new().context("Dock icon update must run on UI thread")?;
        let app = NSApplication::sharedApplication(mtm);
        // Dock icon style is independent of the app's light/dark appearance.
        // Always install our selected image, even when a native catalog exists.
        let icon = &self.images[if appearance == AppAppearance::Light {
            0
        } else {
            1
        }];
        // SAFETY: called on the UI thread; the retained NSImage remains valid.
        unsafe {
            app.setApplicationIconImage(Some(icon));
        }
        Ok(())
    }
}
