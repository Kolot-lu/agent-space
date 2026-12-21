//! Entry, size and ratio limits, plus destination-exists handling.

use super::support::{assert_isolated, tar_file, work_dir, write_tar, write_zip, zip_file};
use kas_runtime::archive::{ArchiveError, ArchiveFormat, UnpackOptions, unpack};
use std::fs;
use std::io::Write;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

#[test]
fn rejects_too_many_entries() {
    let (root, parent, dest) = work_dir();
    let archive = parent.join("many.zip");
    write_zip(&archive, |zip| {
        zip_file(zip, "a.txt", b"a", 0o644);
        zip_file(zip, "b.txt", b"b", 0o644);
    });
    let options = UnpackOptions::default().max_entries(1);
    let err = unpack(&archive, ArchiveFormat::Zip, &dest, &options).expect_err("count");
    assert!(matches!(err, ArchiveError::TooManyEntries { limit: 1 }));
    assert_isolated(root.path(), &parent, &dest, false);
}

#[test]
fn rejects_oversized_entry_and_total() {
    let (root, parent, dest) = work_dir();
    let archive = parent.join("big.zip");
    write_zip(&archive, |zip| zip_file(zip, "a.txt", b"abcdef", 0o644));
    let entry = UnpackOptions::default().max_entry_bytes(3);
    let err = unpack(&archive, ArchiveFormat::Zip, &dest, &entry).expect_err("entry");
    assert!(matches!(err, ArchiveError::EntryTooLarge { limit: 3, .. }));
    assert_isolated(root.path(), &parent, &dest, false);

    let dest_total = parent.join("total");
    write_zip(&archive, |zip| {
        zip_file(zip, "a.txt", b"abc", 0o644);
        zip_file(zip, "b.txt", b"def", 0o644);
    });
    let total = UnpackOptions::default().max_total_bytes(4);
    let err = unpack(&archive, ArchiveFormat::Zip, &dest_total, &total).expect_err("total");
    assert!(matches!(err, ArchiveError::TooLarge { limit: 4 }));
    assert!(!dest_total.exists());
}

#[test]
fn rejects_high_compression_ratio() {
    let (root, parent, dest) = work_dir();
    let archive = parent.join("zeros.zip");
    write_zero_zip(&archive, 50 * 1024 * 1024);
    let options = UnpackOptions::default().max_ratio(100);
    let err = unpack(&archive, ArchiveFormat::Zip, &dest, &options).expect_err("ratio");
    assert!(matches!(err, ArchiveError::RatioExceeded { limit: 100 }));
    assert_isolated(root.path(), &parent, &dest, false);
}

fn write_zero_zip(path: &std::path::Path, size: usize) {
    let file = fs::File::create(path).expect("zip");
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file("zeros.bin", options).expect("start");
    let chunk = vec![0_u8; 8 * 1024];
    let mut left = size;
    while left > 0 {
        let n = left.min(chunk.len());
        zip.write_all(&chunk[..n]).expect("zeros");
        left -= n;
    }
    zip.finish().expect("finish");
}

#[test]
fn destination_exists_leaves_content() {
    let (_root, parent, dest) = work_dir();
    fs::create_dir(&dest).expect("dest");
    fs::write(dest.join("keep.txt"), b"stay").expect("keep");
    let archive = parent.join("ok.tar");
    write_tar(&archive, |builder| tar_file(builder, "a.txt", b"a", 0o644));
    let err = unpack(
        &archive,
        ArchiveFormat::Tar,
        &dest,
        &UnpackOptions::default(),
    )
    .expect_err("exists");
    assert!(matches!(err, ArchiveError::DestinationExists { .. }));
    assert_eq!(fs::read(dest.join("keep.txt")).expect("keep"), b"stay");
    assert!(!dest.join("a.txt").exists());
}
