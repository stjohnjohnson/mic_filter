#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrayVisual {
    Stopped,
    Muted,
    Running,
    Active,
}

pub(crate) fn tray_png(visual: TrayVisual) -> &'static [u8] {
    match visual {
        TrayVisual::Stopped => {
            include_bytes!(concat!(env!("MIC_FILTER_ICON_DIR"), "/tray/stopped-32.png"))
        }
        TrayVisual::Muted => {
            include_bytes!(concat!(env!("MIC_FILTER_ICON_DIR"), "/tray/muted-32.png"))
        }
        TrayVisual::Running => {
            include_bytes!(concat!(env!("MIC_FILTER_ICON_DIR"), "/tray/running-32.png"))
        }
        TrayVisual::Active => {
            include_bytes!(concat!(env!("MIC_FILTER_ICON_DIR"), "/tray/active-32.png"))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AppAppearance {
    Light,
    Dark,
}

pub(crate) fn app_png(appearance: AppAppearance) -> &'static [u8] {
    match appearance {
        AppAppearance::Light => APP_PNG,
        AppAppearance::Dark => include_bytes!(concat!(
            env!("MIC_FILTER_ICON_DIR"),
            "/app/app-dark-256.png"
        )),
    }
}

pub(crate) const APP_PNG: &[u8] = include_bytes!(concat!(
    env!("MIC_FILTER_ICON_DIR"),
    "/app/app-light-256.png"
));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_states_are_distinct_transparent_rgba_assets() {
        let images: Vec<_> = [
            TrayVisual::Stopped,
            TrayVisual::Muted,
            TrayVisual::Running,
            TrayVisual::Active,
        ]
        .map(|state| {
            image::load_from_memory(tray_png(state))
                .unwrap()
                .into_rgba8()
        })
        .into_iter()
        .collect();
        for (i, image) in images.iter().enumerate() {
            assert_eq!(image.dimensions(), (32, 32));
            assert_eq!(image.get_pixel(0, 0).0[3], 0);
            for other in &images[..i] {
                assert_ne!(image, other);
            }
        }
        assert_eq!(images[2].get_pixel(12, 16).0[3], 0);
        assert_eq!(images[3].get_pixel(12, 16).0, [0x18, 0xB6, 0x6A, 255]);
        assert_eq!(images[3].get_pixel(20, 18).0, [255; 4]);
    }

    #[test]
    fn app_identity_decodes_at_window_icon_size() {
        let app = image::load_from_memory(APP_PNG).unwrap().into_rgba8();
        assert_eq!(app.dimensions(), (256, 256));
        assert_eq!(app.get_pixel(0, 0).0[3], 0);
    }

    #[test]
    fn app_appearances_have_full_housings_and_a_shared_bright_meter() {
        let light = image::load_from_memory(app_png(AppAppearance::Light))
            .unwrap()
            .into_rgba8();
        let dark = image::load_from_memory(app_png(AppAppearance::Dark))
            .unwrap()
            .into_rgba8();
        for icon in [&light, &dark] {
            assert_eq!(icon.dimensions(), (256, 256));
            assert_eq!(icon.get_pixel(0, 0).0[3], 0);
            assert!(
                icon.get_pixel(128, 40).0[3] >= 250,
                "full tile, not a floating gauge"
            );
            let dial = icon.get_pixel(100, 130).0;
            assert!(
                dial[0] > 180 && dial[1] > 170 && dial[2] > 140,
                "cream instrument face"
            );
        }
        assert!(light.get_pixel(128, 40).0[0] > 160);
        assert!(dark.get_pixel(128, 40).0[0] < 100);
        assert_ne!(light, dark);
        assert_eq!(
            APP_PNG,
            app_png(AppAppearance::Light),
            "silver packaged fallback"
        );
    }

    #[test]
    fn mute_uses_a_horizontal_badge_instead_of_a_diagonal_slash() {
        let muted = image::load_from_memory(tray_png(TrayVisual::Muted))
            .unwrap()
            .into_rgba8();
        // The top of the old diagonal slash is clear; the lower-right badge
        // has a solid red rim and a white horizontal center dash.
        assert_eq!(muted.get_pixel(24, 10).0[3], 0);
        assert_eq!(muted.get_pixel(27, 23).0, [255; 4]);
        let rim = muted.get_pixel(27, 26).0;
        assert!(rim[0] > 200 && rim[1] < 100 && rim[2] < 100 && rim[3] == 255);
    }
}
