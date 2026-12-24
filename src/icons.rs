pub(crate) const APP_PNG: &[u8] = include_bytes!(concat!(
    env!("MIC_FILTER_ICON_DIR"),
    "/app/app-light-256.png"
));

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn app_identity_decodes_at_window_icon_size() {
        let app = image::load_from_memory(APP_PNG).unwrap().into_rgba8();
        assert_eq!(app.dimensions(), (256, 256));
        assert_eq!(app.get_pixel(0, 0).0[3], 0);
    }
}
