//! Helpers that build archives in memory for unpack tests.

use flate2::write::GzEncoder;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use tar::{Builder, EntryType, Header};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub(super) fn work_dir() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().expect("temp");
    let parent = root.path().join("work");
    fs::create_dir(&parent).expect("work");
    fs::write(root.path().join("outside"), b"keep").expect("marker");
    (root, parent.clone(), parent.join("out"))
}

pub(super) fn assert_isolated(root: &Path, parent: &Path, dest: &Path, unpacked_ok: bool) {
    assert_eq!(
        fs::read(root.join("outside")).expect("marker"),
        b"keep",
        "nothing outside the dest parent may change"
    );
    let mut names: Vec<_> = fs::read_dir(parent)
        .expect("parent")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    names.sort();
    if unpacked_ok {
        assert!(dest.is_dir(), "successful unpack creates dest");
        assert!(
            names.iter().all(|name| {
                let text = name.to_string_lossy();
                text == "out" || !text.contains("partial")
            }),
            "partial dirs must be gone: {names:?}"
        );
    } else {
        assert!(!dest.exists(), "failed unpack must not leave dest");
        assert!(
            names
                .iter()
                .all(|name| !name.to_string_lossy().contains("partial")),
            "partial dirs must be gone: {names:?}"
        );
    }
}

pub(super) fn write_zip(path: &Path, build: impl FnOnce(&mut ZipWriter<fs::File>)) {
    let file = fs::File::create(path).expect("zip file");
    let mut zip = ZipWriter::new(file);
    build(&mut zip);
    zip.finish().expect("finish zip");
}

pub(super) fn zip_file(zip: &mut ZipWriter<fs::File>, name: &str, data: &[u8], mode: u32) {
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(mode);
    zip.start_file(name, options).expect("start file");
    zip.write_all(data).expect("write file");
}

pub(super) fn zip_dir(zip: &mut ZipWriter<fs::File>, name: &str) {
    zip.add_directory(name, SimpleFileOptions::default())
        .expect("dir");
}

pub(super) fn write_tar(path: &Path, build: impl FnOnce(&mut Builder<Vec<u8>>)) -> Vec<u8> {
    let mut builder = Builder::new(Vec::new());
    build(&mut builder);
    let bytes = builder.into_inner().expect("tar bytes");
    fs::write(path, &bytes).expect("write tar");
    bytes
}

pub(super) fn write_tar_gz(path: &Path, tar_bytes: &[u8]) {
    let mut encoder = GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(tar_bytes).expect("gzip");
    fs::write(path, encoder.finish().expect("gz")).expect("write tar.gz");
}

pub(super) fn tar_file(builder: &mut Builder<Vec<u8>>, name: &str, data: &[u8], mode: u32) {
    let mut header = Header::new_ustar();
    header.set_path(name).expect("path");
    header.set_size(data.len() as u64);
    header.set_mode(mode);
    header.set_cksum();
    builder.append(&header, data).expect("append");
}

pub(super) fn tar_dir(builder: &mut Builder<Vec<u8>>, name: &str) {
    let mut header = Header::new_ustar();
    header.set_entry_type(EntryType::Directory);
    header.set_path(name).expect("path");
    header.set_size(0);
    header.set_mode(0o755);
    header.set_cksum();
    builder.append(&header, io::empty()).expect("dir");
}

pub(super) fn tar_raw_name(name: &[u8], data: &[u8]) -> Vec<u8> {
    let mut builder = Builder::new(Vec::new());
    let mut header = Header::new_gnu();
    let slot = &mut header.as_old_mut().name;
    slot.fill(0);
    slot[..name.len()].copy_from_slice(name);
    header.set_size(data.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    builder.append(&header, data).expect("raw tar");
    builder.into_inner().expect("bytes")
}

pub(super) fn tar_link(path: &Path, name: &str, target: &str, kind: EntryType) {
    write_tar(path, |builder| {
        let mut header = Header::new_ustar();
        header.set_entry_type(kind);
        header.set_path(name).expect("path");
        header.set_link_name(target).expect("link");
        header.set_size(0);
        header.set_mode(0o777);
        header.set_cksum();
        builder.append(&header, io::empty()).expect("link");
    });
}

pub(super) fn tar_special(path: &Path, name: &str, kind: EntryType) {
    write_tar(path, |builder| {
        let mut header = Header::new_ustar();
        header.set_entry_type(kind);
        header.set_path(name).expect("path");
        header.set_size(0);
        header.set_mode(0o644);
        if matches!(kind, EntryType::Char | EntryType::Block) {
            header.set_device_major(1).expect("major");
            header.set_device_minor(3).expect("minor");
        }
        header.set_cksum();
        builder.append(&header, io::empty()).expect("special");
    });
}
