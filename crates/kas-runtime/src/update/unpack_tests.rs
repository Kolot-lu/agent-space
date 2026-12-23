#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::unpack::{Limits, stage_with};
use super::{MAX_ARCHIVE_BYTES, Os, stage_archive, staged_path};
use flate2::{Compression, write::GzEncoder};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

const LIMITS: Limits = Limits {
    archive: MAX_ARCHIVE_BYTES,
    binary: 1024,
};

struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn exe(&self) -> PathBuf {
        self.dir.path().join("bin").join("kas")
    }

    fn archive(&self, name: &str, bytes: &[u8]) -> (PathBuf, String) {
        let path = self.dir.path().join(name);
        std::fs::create_dir_all(self.exe().parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        (path, hex::encode(Sha256::digest(bytes)))
    }
}

/// `(name, type, body)` entries; the name is written raw so `..` and `/x` are possible.
fn tar_gz(entries: &[(&str, tar::EntryType, &[u8])]) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    for (name, kind, body) in entries {
        let mut header = tar::Header::new_gnu();
        header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
        header.set_entry_type(*kind);
        header.set_size(body.len() as u64);
        header.set_mode(0o644);
        if *kind == tar::EntryType::Symlink {
            header.set_link_name("/bin/sh").unwrap();
        }
        header.set_cksum();
        tar.append(&header, *body).unwrap();
    }
    let raw = tar.into_inner().unwrap();
    let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
    gz.write_all(&raw).unwrap();
    gz.finish().unwrap()
}

fn zip_of(entries: &[(&str, &[u8])], symlink: bool) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, body) in entries {
        if symlink {
            zip.add_symlink(*name, "/bin/sh", options).unwrap();
        } else {
            zip.start_file(*name, options).unwrap();
            zip.write_all(body).unwrap();
        }
    }
    zip.finish().unwrap().into_inner()
}

const FILE: tar::EntryType = tar::EntryType::Regular;

#[test]
fn stages_a_good_tar_gz() {
    let fx = Fixture::new();
    let (path, hash) = fx.archive("a.tar.gz", &tar_gz(&[("kas", FILE, b"BIN")]));
    let staged = stage_archive(&path, &hash, "aarch64-apple-darwin", &fx.exe()).unwrap();
    assert_eq!(staged, staged_path(&fx.exe(), Os::Unix));
    assert!(staged.ends_with(".kas.new"));
    assert_eq!(std::fs::read(&staged).unwrap(), b"BIN");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&staged).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }
}

#[test]
fn stages_a_good_zip_as_exe() {
    let fx = Fixture::new();
    let (path, hash) = fx.archive("a.zip", &zip_of(&[("kas.exe", b"WIN")], false));
    let staged = stage_archive(&path, &hash, "x86_64-pc-windows-msvc", &fx.exe()).unwrap();
    assert!(staged.ends_with(".kas.new.exe"));
    assert_eq!(std::fs::read(staged).unwrap(), b"WIN");
}

#[test]
fn tolerates_a_dot_slash_prefix() {
    let fx = Fixture::new();
    let (path, hash) = fx.archive("a.tar.gz", &tar_gz(&[("./kas", FILE, b"BIN")]));
    assert!(stage_archive(&path, &hash, "aarch64-apple-darwin", &fx.exe()).is_ok());
}

#[test]
fn rejects_a_wrong_hash_and_stages_nothing() {
    let fx = Fixture::new();
    let (path, _) = fx.archive("a.tar.gz", &tar_gz(&[("kas", FILE, b"BIN")]));
    let wrong = "0".repeat(64);
    assert!(stage_archive(&path, &wrong, "aarch64-apple-darwin", &fx.exe()).is_err());
    assert!(!staged_path(&fx.exe(), Os::Unix).exists());
}

fn rejected(fx: &Fixture, bytes: &[u8], os: Os) {
    let (path, hash) = fx.archive("bad", bytes);
    let result = stage_with(&path, &hash, os, &fx.exe(), LIMITS);
    assert!(result.is_err());
    assert!(
        !staged_path(&fx.exe(), os).exists(),
        "nothing may stay staged"
    );
}

#[test]
fn rejects_unexpected_tar_content() {
    let fx = Fixture::new();
    rejected(
        &fx,
        &tar_gz(&[("kas", FILE, b"B"), ("README", FILE, b"x")]),
        Os::Unix,
    );
    rejected(
        &fx,
        &tar_gz(&[("README", FILE, b"x"), ("kas", FILE, b"B")]),
        Os::Unix,
    );
    rejected(&fx, &tar_gz(&[("../kas", FILE, b"B")]), Os::Unix);
    rejected(&fx, &tar_gz(&[("/kas", FILE, b"B")]), Os::Unix);
    rejected(&fx, &tar_gz(&[("dir/kas", FILE, b"B")]), Os::Unix);
    rejected(
        &fx,
        &tar_gz(&[("kas", tar::EntryType::Symlink, b"")]),
        Os::Unix,
    );
    rejected(
        &fx,
        &tar_gz(&[("kas", tar::EntryType::Link, b"")]),
        Os::Unix,
    );
    rejected(
        &fx,
        &tar_gz(&[("kas", tar::EntryType::Char, b"")]),
        Os::Unix,
    );
    rejected(
        &fx,
        &tar_gz(&[("kas", tar::EntryType::Directory, b"")]),
        Os::Unix,
    );
    rejected(&fx, &tar_gz(&[("kas.exe", FILE, b"B")]), Os::Unix);
    rejected(&fx, &tar_gz(&[]), Os::Unix);
    rejected(&fx, b"not an archive", Os::Unix);
}

#[test]
fn rejects_unexpected_zip_content() {
    let fx = Fixture::new();
    rejected(
        &fx,
        &zip_of(&[("kas.exe", b"B"), ("x", b"y")], false),
        Os::Windows,
    );
    rejected(&fx, &zip_of(&[("../kas.exe", b"B")], false), Os::Windows);
    rejected(&fx, &zip_of(&[("kas", b"B")], false), Os::Windows);
    rejected(&fx, &zip_of(&[("kas.exe", b"")], true), Os::Windows);
    rejected(&fx, &zip_of(&[], false), Os::Windows);
}

#[test]
fn rejects_oversize_archive_and_binary() {
    let fx = Fixture::new();
    let bytes = tar_gz(&[("kas", FILE, b"BIN")]);
    let (path, hash) = fx.archive("a.tar.gz", &bytes);
    let small = Limits {
        archive: 10,
        binary: 1024,
    };
    assert!(stage_with(&path, &hash, Os::Unix, &fx.exe(), small).is_err());
    let tiny = Limits {
        archive: MAX_ARCHIVE_BYTES,
        binary: 2,
    };
    assert!(stage_with(&path, &hash, Os::Unix, &fx.exe(), tiny).is_err());
    assert!(!staged_path(&fx.exe(), Os::Unix).exists());
}

#[test]
fn staged_path_sits_next_to_the_exe() {
    let exe = Path::new("/opt/kas/kas");
    assert_eq!(staged_path(exe, Os::Unix), Path::new("/opt/kas/.kas.new"));
    let exe = Path::new("/opt/kas/kas.exe");
    assert_eq!(
        staged_path(exe, Os::Windows),
        Path::new("/opt/kas/.kas.new.exe")
    );
}
