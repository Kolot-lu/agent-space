//! `FsProjectAssets` icon decode / crop / validation tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use image::{ImageBuffer, ImageFormat, Rgba};
use kas_app::ProjectAssets;
use kas_domain::ProjectId;
use kas_runtime::FsProjectAssets;
use std::io::Cursor;
use uuid::Uuid;

fn assets() -> (tempfile::TempDir, FsProjectAssets) {
    let dir = tempfile::tempdir().expect("temp");
    let assets = FsProjectAssets::new(dir.path()).expect("assets");
    (dir, assets)
}

fn project_id() -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(42))
}

fn write_sample(path: &std::path::Path, width: u32, height: u32, format: ImageFormat) {
    let rgba: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_fn(width, height, |x, y| {
        #[allow(clippy::cast_possible_truncation)]
        let pixel = Rgba([(x % 256) as u8, (y % 256) as u8, 128, 255]);
        pixel
    });
    let mut bytes = Cursor::new(Vec::new());
    match format {
        ImageFormat::Jpeg => {
            let rgb = image::DynamicImage::ImageRgba8(rgba).to_rgb8();
            rgb.write_to(&mut bytes, format).expect("encode jpeg");
        }
        _ => rgba.write_to(&mut bytes, format).expect("encode png"),
    }
    std::fs::write(path, bytes.into_inner()).expect("write");
}

#[tokio::test]
async fn png_and_jpeg_become_256_square_png() {
    let (dir, assets) = assets();
    let id = project_id();
    for (name, format) in [("a.png", ImageFormat::Png), ("b.jpg", ImageFormat::Jpeg)] {
        let source = dir.path().join(name);
        write_sample(&source, 40, 20, format);
        let file = assets.save_icon(id, &source).await.expect("save");
        assert_eq!(file, "icon.png");
        let bytes = assets.read_icon(id, &file).await.expect("read");
        let decoded = image::load_from_memory(&bytes).expect("decode");
        assert_eq!(decoded.width(), 256);
        assert_eq!(decoded.height(), 256);
    }
}

#[tokio::test]
async fn non_square_is_center_cropped() {
    let (dir, assets) = assets();
    let id = project_id();
    // 4×2: left half red, right half blue — after center crop of side 2, expect blue-ish right.
    let mut image: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_pixel(4, 2, Rgba([255, 0, 0, 255]));
    for x in 2..4 {
        for y in 0..2 {
            image.put_pixel(x, y, Rgba([0, 0, 255, 255]));
        }
    }
    let source = dir.path().join("wide.png");
    let mut bytes = Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, ImageFormat::Png)
        .expect("encode");
    std::fs::write(&source, bytes.into_inner()).expect("write");
    assets.save_icon(id, &source).await.expect("save");
    let out = assets.read_icon(id, "icon.png").await.expect("read");
    let decoded = image::load_from_memory(&out).expect("decode").into_rgba8();
    let pixel = decoded.get_pixel(128, 128);
    assert!(pixel[2] > pixel[0], "center should come from the blue half");
}

#[tokio::test]
async fn oversized_and_garbage_fail_validation() {
    let (dir, assets) = assets();
    let id = project_id();
    let big = dir.path().join("big.bin");
    std::fs::write(&big, vec![0u8; 5 * 1024 * 1024 + 1]).expect("big");
    let err = assets.save_icon(id, &big).await.expect_err("too big");
    assert!(err.to_string().contains("5 MB"));
    let junk = dir.path().join("junk.bin");
    std::fs::write(&junk, b"not-an-image").expect("junk");
    let err = assets.save_icon(id, &junk).await.expect_err("junk");
    assert!(
        err.to_string().contains("decode") || err.to_string().contains("PNG or JPEG"),
        "{err}"
    );
}

#[tokio::test]
async fn huge_declared_dimensions_are_rejected() {
    let (dir, assets) = assets();
    let id = project_id();
    let source = dir.path().join("huge.png");
    write_png_with_height(&source, 20_000);
    let err = assets.save_icon(id, &source).await.expect_err("limits");
    assert!(err.to_string().contains("too large"), "{err}");
}

/// Tiny PNG whose IHDR claims `height` (CRC patched). Rejected by decode limits.
fn write_png_with_height(path: &std::path::Path, height: u32) {
    write_sample(path, 1, 1, ImageFormat::Png);
    let mut bytes = std::fs::read(path).expect("read");
    // signature(8) + length(4) + "IHDR"(4) + width(4) → height at offset 20
    bytes[20..24].copy_from_slice(&height.to_be_bytes());
    let crc = png_crc32(&bytes[12..29]);
    bytes[29..33].copy_from_slice(&crc.to_be_bytes());
    std::fs::write(path, bytes).expect("rewrite");
}

fn png_crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if crc & 1 == 0 {
                crc >>= 1;
            } else {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            }
        }
    }
    !crc
}

#[tokio::test]
async fn read_icon_rejects_path_separators() {
    let (_dir, assets) = assets();
    let err = assets
        .read_icon(project_id(), "../x")
        .await
        .expect_err("traversal");
    assert!(err.to_string().contains("separators"));
}

#[tokio::test]
async fn remove_project_assets_is_idempotent() {
    let (dir, assets) = assets();
    let id = project_id();
    let source = dir.path().join("a.png");
    write_sample(&source, 16, 16, ImageFormat::Png);
    assets.save_icon(id, &source).await.expect("save");
    assets.remove_project_assets(id).await.expect("remove");
    assets
        .remove_project_assets(id)
        .await
        .expect("remove again");
}
