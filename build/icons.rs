use std::{error::Error, fs, io::Cursor, path::Path};

use image::{ImageFormat, RgbaImage, imageops::FilterType};
use resvg::{tiny_skia, usvg};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const APP_SIZES: [u32; 10] = [16, 20, 24, 32, 48, 64, 128, 256, 512, 1024];
const TRAY_SIZES: [u32; 5] = [16, 20, 24, 32, 48];

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    if fs::read(path).ok().as_deref() != Some(bytes) {
        fs::create_dir_all(path.parent().ok_or("output has no parent")?)?;
        fs::write(path, bytes)?;
    }
    Ok(())
}

fn png(image: RgbaImage) -> Result<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png)?;
    Ok(bytes.into_inner())
}

fn resize_app(master: &image::Rgba32FImage, size: u32) -> RgbaImage {
    let resized = image::imageops::resize(master, size, size, FilterType::Lanczos3);
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    RgbaImage::from_fn(size, size, |x, y| {
        let pixel = resized.get_pixel(x, y);
        let alpha = byte(pixel[3]);
        if alpha == 0 {
            image::Rgba([0, 0, 0, 0])
        } else {
            image::Rgba([
                byte(pixel[0] / pixel[3]),
                byte(pixel[1] / pixel[3]),
                byte(pixel[2] / pixel[3]),
                alpha,
            ])
        }
    })
}

fn ico(frames: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let frames: Vec<_> = frames.iter().filter(|(size, _)| *size <= 256).collect();
    let mut bytes = vec![0, 0, 1, 0];
    bytes.extend_from_slice(&(frames.len() as u16).to_le_bytes());
    let mut offset = 6 + frames.len() * 16;
    for (size, data) in &frames {
        // ICO stores 256 as zero; PNG payloads retain full RGBA transparency.
        bytes.extend_from_slice(&[*size as u8, *size as u8, 0, 0]);
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&32_u16.to_le_bytes());
        bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += data.len();
    }
    for (_, data) in frames {
        bytes.extend_from_slice(data);
    }
    bytes
}

fn icns(frames: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut chunks = Vec::new();
    for (kind, size) in [
        (*b"icp4", 16),
        (*b"icp5", 32),
        (*b"icp6", 64),
        (*b"ic07", 128),
        (*b"ic08", 256),
        (*b"ic09", 512),
        (*b"ic10", 1024),
        (*b"ic11", 32),
        (*b"ic12", 64),
        (*b"ic13", 256),
        (*b"ic14", 512),
    ] {
        let data = &frames.iter().find(|(s, _)| *s == size).unwrap().1;
        chunks.extend_from_slice(&kind);
        chunks.extend_from_slice(&((data.len() + 8) as u32).to_be_bytes());
        chunks.extend_from_slice(data);
    }
    let mut bytes = b"icns".to_vec();
    bytes.extend_from_slice(&((chunks.len() + 8) as u32).to_be_bytes());
    bytes.extend(chunks);
    bytes
}

pub fn generate(root: &Path, output: &Path) -> Result<()> {
    let source = root.join("assets/icons/source");
    for theme in ["light", "dark"] {
        let mut master = image::open(source.join(format!("app-{theme}.png")))?.into_rgba32f();
        // Resample premultiplied colors, then restore straight alpha for PNG.
        for pixel in master.pixels_mut() {
            let alpha = pixel[3];
            for channel in &mut pixel.0[..3] {
                *channel *= alpha;
            }
        }
        let mut frames = Vec::new();
        for size in APP_SIZES {
            let data = png(resize_app(&master, size))?;
            write(&output.join(format!("app/app-{theme}-{size}.png")), &data)?;
            if size == 1024 {
                write(
                    &output.join(format!("macos/MicProcessor.icon/Assets/{theme}.png")),
                    &data,
                )?;
            }
            frames.push((size, data));
        }
        let suffix = if theme == "light" { "" } else { "-dark" };
        write(
            &output.join(format!("app/mic-processor{suffix}.ico")),
            &ico(&frames),
        )?;
        write(
            &output.join(format!("app/mic-processor{suffix}.icns")),
            &icns(&frames),
        )?;
    }
    write(
        &output.join("macos/MicProcessor.icon/icon.json"),
        &fs::read(root.join("packaging/macos/MicProcessor.icon/icon.json"))?,
    )?;
    for state in ["stopped", "muted", "running", "active"] {
        let tree = usvg::Tree::from_data(
            &fs::read(source.join(format!("{state}.svg")))?,
            &usvg::Options::default(),
        )?;
        for size in TRAY_SIZES {
            let mut pixmap = tiny_skia::Pixmap::new(size, size).ok_or("invalid tray icon size")?;
            let transform = tiny_skia::Transform::from_scale(
                size as f32 / tree.size().width(),
                size as f32 / tree.size().height(),
            );
            resvg::render(&tree, transform, &mut pixmap.as_mut());
            let rgba: Vec<u8> = pixmap
                .pixels()
                .iter()
                .flat_map(|pixel| {
                    let color = pixel.demultiply();
                    [color.red(), color.green(), color.blue(), color.alpha()]
                })
                .collect();
            let image = RgbaImage::from_raw(size, size, rgba).ok_or("invalid rendered icon")?;
            write(
                &output.join(format!("tray/{state}-{size}.png")),
                &png(image)?,
            )?;
        }
    }
    Ok(())
}
