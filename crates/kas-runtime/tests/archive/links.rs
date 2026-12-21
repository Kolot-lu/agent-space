//! Symlink, hard-link and special-entry handling.

use super::support::{tar_link, tar_special, work_dir, write_zip};
use kas_runtime::archive::{
    ArchiveError, ArchiveFormat, LinkPolicy, SkipReason, UnpackOptions, unpack,
};
use std::fs;
use std::io::Write;
use tar::EntryType;
use zip::System;
use zip::write::SimpleFileOptions;

#[test]
fn tar_and_zip_links_are_skipped_or_refused() {
    check_tar_link(EntryType::Symlink, SkipReason::Symlink, "../../outside");
    check_tar_link(EntryType::Link, SkipReason::HardLink, "nested/readme.txt");
    check_zip_symlink();
}

fn check_tar_link(kind: EntryType, reason: SkipReason, target: &str) {
    let (_root, parent, dest) = work_dir();
    let archive = parent.join("link.tar");
    tar_link(&archive, "jump", target, kind);
    let skip = UnpackOptions::default().links(LinkPolicy::Skip);
    let report = unpack(&archive, ArchiveFormat::Tar, &dest, &skip).expect("skip link");
    assert_eq!(report.skipped.len(), 1);
    assert_eq!(report.skipped[0].reason, reason);
    assert!(!dest.join("jump").exists());
    assert!(fs::symlink_metadata(dest.join("jump")).is_err());

    let dest_refuse = parent.join("refuse");
    let refuse = UnpackOptions::default().links(LinkPolicy::Refuse);
    let err = unpack(&archive, ArchiveFormat::Tar, &dest_refuse, &refuse).expect_err("refuse");
    assert!(matches!(err, ArchiveError::LinkRefused { .. }));
    assert!(!dest_refuse.exists());
}

fn check_zip_symlink() {
    let (_root, parent, dest) = work_dir();
    let archive = parent.join("link.zip");
    write_zip(&archive, |zip| {
        let options = SimpleFileOptions::default()
            .system(System::Unix)
            .external_attributes(0o120_777 << 16);
        zip.start_file("jump", options).expect("symlink entry");
        zip.write_all(b"../../outside").expect("target");
    });
    let skip = UnpackOptions::default().links(LinkPolicy::Skip);
    let report = unpack(&archive, ArchiveFormat::Zip, &dest, &skip).expect("skip zip link");
    assert_eq!(report.skipped.len(), 1);
    assert_eq!(report.skipped[0].reason, SkipReason::Symlink);
    assert!(!dest.join("jump").exists());

    let dest_refuse = parent.join("refuse-zip");
    let refuse = UnpackOptions::default().links(LinkPolicy::Refuse);
    let err = unpack(&archive, ArchiveFormat::Zip, &dest_refuse, &refuse).expect_err("refuse zip");
    assert!(matches!(err, ArchiveError::LinkRefused { .. }));
    assert!(!dest_refuse.exists());
}

#[test]
fn tar_devices_and_fifo_are_skipped() {
    skip_special("chr", EntryType::Char, SkipReason::Device);
    skip_special("blk", EntryType::Block, SkipReason::Device);
    skip_special("pipe", EntryType::Fifo, SkipReason::Fifo);
}

fn skip_special(name: &str, kind: EntryType, reason: SkipReason) {
    let (_root, parent, dest) = work_dir();
    let archive = parent.join(format!("{name}.tar"));
    tar_special(&archive, name, kind);
    let report = unpack(
        &archive,
        ArchiveFormat::Tar,
        &dest,
        &UnpackOptions::default(),
    )
    .expect("skip special");
    assert_eq!(report.skipped.len(), 1);
    assert_eq!(report.skipped[0].reason, reason);
    assert!(!dest.join(name).exists());
}
