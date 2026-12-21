//! Path-escape rejection for zip and tar names.

use super::support::{assert_isolated, tar_raw_name, work_dir, write_zip, zip_file};
use kas_runtime::archive::{ArchiveError, ArchiveFormat, UnpackOptions, unpack};
use std::fs;
use std::path::Path;

const ESCAPES: &[&str] = &["../x", "a/../../x", "/etc/x", r"C:\x", "C:/x"];

#[test]
fn zip_and_tar_reject_escaping_names() {
    for name in ESCAPES {
        reject_zip(name);
        reject_tar(name.as_bytes());
    }
}

fn reject_zip(name: &str) {
    let (root, parent, dest) = work_dir();
    let archive = parent.join("evil.zip");
    write_zip(&archive, |zip| zip_file(zip, name, b"nope", 0o644));
    let err = unpack(
        &archive,
        ArchiveFormat::Zip,
        &dest,
        &UnpackOptions::default(),
    )
    .expect_err("zip escape");
    assert!(
        matches!(err, ArchiveError::PathEscape { .. }),
        "expected PathEscape for {name}, got {err:?}"
    );
    assert_isolated(root.path(), &parent, &dest, false);
    assert!(!Path::new("/etc/x").exists() || name != "/etc/x");
    assert!(!parent.join("x").exists());
}

fn reject_tar(name: &[u8]) {
    let (root, parent, dest) = work_dir();
    let archive = parent.join("evil.tar");
    fs::write(&archive, tar_raw_name(name, b"nope")).expect("tar");
    let err = unpack(
        &archive,
        ArchiveFormat::Tar,
        &dest,
        &UnpackOptions::default(),
    )
    .expect_err("tar escape");
    assert!(
        matches!(err, ArchiveError::PathEscape { .. }),
        "expected PathEscape for {}, got {err:?}",
        String::from_utf8_lossy(name)
    );
    assert_isolated(root.path(), &parent, &dest, false);
    assert!(!parent.join("x").exists());
}
