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
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrayVisual {
    Stopped,
    Muted,
    Running,
    Active,
}

pub(crate) fn tray_png(visual: TrayVisual) -> &'static [u8] {
    match visual {
        TrayVisual::Stopped => include_bytes!("../assets/icons/tray/stopped-32.png"),
        TrayVisual::Muted => include_bytes!("../assets/icons/tray/muted-32.png"),
        TrayVisual::Running => include_bytes!("../assets/icons/tray/running-32.png"),
        TrayVisual::Active => include_bytes!("../assets/icons/tray/active-32.png"),
    }
}

pub(crate) const APP_PNG: &[u8] = include_bytes!("../assets/icons/app/app-256.png");
