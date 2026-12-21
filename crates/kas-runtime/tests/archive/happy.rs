//! Happy-path unpacking and format detection.

use super::support::{
    tar_dir, tar_file, work_dir, write_tar, write_tar_gz, write_zip, zip_dir, zip_file,
};
use kas_runtime::archive::{ArchiveFormat, UnpackOptions, unpack};
use std::fs;
use std::io::Write;

#[test]
fn unpacks_zip_tar_and_tar_gz() {
    unpack_one(ArchiveFormat::Zip);
    unpack_one(ArchiveFormat::Tar);
    unpack_one(ArchiveFormat::TarGz);
}

fn unpack_one(format: ArchiveFormat) {
    let (_root, parent, dest) = work_dir();
    let archive = parent.join(match format {
        ArchiveFormat::Zip => "sample.zip",
        ArchiveFormat::Tar => "sample.tar",
        ArchiveFormat::TarGz => "sample.tar.gz",
    });
    write_sample(&archive, format);
    let report = unpack(&archive, format, &dest, &UnpackOptions::default()).expect("unpack");
    assert_eq!(
        fs::read(dest.join("nested/readme.txt")).expect("readme"),
        b"hi"
    );
    assert!(dest.join("empty").is_dir());
    assert_eq!(report.files, 2);
    assert_eq!(report.dirs, 2);
    assert_eq!(report.bytes, 2 + run_script().len() as u64);
    assert_eq!(report.skipped, []);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(dest.join("nested/run.sh"))
            .expect("script")
            .permissions()
            .mode();
        assert_ne!(mode & 0o111, 0, "executable bit kept");
    }
}

fn write_sample(path: &std::path::Path, format: ArchiveFormat) {
    match format {
        ArchiveFormat::Zip => write_zip(path, |zip| {
            zip_dir(zip, "nested");
            zip_dir(zip, "empty");
            zip_file(zip, "nested/readme.txt", b"hi", 0o644);
            zip_file(zip, "nested/run.sh", run_script(), 0o755);
        }),
        ArchiveFormat::Tar | ArchiveFormat::TarGz => {
            let tar_path = path.with_extension("tar-bytes");
            let bytes = write_tar(&tar_path, |builder| {
                tar_dir(builder, "nested");
                tar_dir(builder, "empty");
                tar_file(builder, "nested/readme.txt", b"hi", 0o644);
                tar_file(builder, "nested/run.sh", run_script(), 0o755);
            });
            if format == ArchiveFormat::TarGz {
                write_tar_gz(path, &bytes);
            } else {
                fs::write(path, bytes).expect("tar");
            }
            let _ = fs::remove_file(tar_path);
        }
    }
}

fn run_script() -> &'static [u8] {
    b"#!/bin/sh\n"
}

#[test]
fn detect_uses_magic_then_extension() {
    let (_root, parent, _dest) = work_dir();
    let zip_magic = parent.join("blob.bin");
    write_zip(&zip_magic, |zip| zip_file(zip, "a.txt", b"a", 0o644));
    assert_eq!(
        ArchiveFormat::detect(&zip_magic).expect("detect"),
        Some(ArchiveFormat::Zip)
    );

    let tar_magic = parent.join("plain.bin");
    write_tar(&tar_magic, |builder| {
        tar_file(builder, "a.txt", b"a", 0o644);
    });
    assert_eq!(
        ArchiveFormat::detect(&tar_magic).expect("detect"),
        Some(ArchiveFormat::Tar)
    );

    let gz_magic = parent.join("packed.bin");
    let tar_bytes = fs::read(&tar_magic).expect("tar");
    write_tar_gz(&gz_magic, &tar_bytes);
    assert_eq!(
        ArchiveFormat::detect(&gz_magic).expect("detect"),
        Some(ArchiveFormat::TarGz)
    );

    let by_ext = parent.join("named.tar");
    fs::write(&by_ext, b"not-a-tar").expect("named");
    assert_eq!(
        ArchiveFormat::detect(&by_ext).expect("detect"),
        Some(ArchiveFormat::Tar)
    );
    let tgz = parent.join("named.tgz");
    fs::write(&tgz, b"not-gzip").expect("tgz");
    assert_eq!(
        ArchiveFormat::detect(&tgz).expect("detect"),
        Some(ArchiveFormat::TarGz)
    );
    let zip_ext = parent.join("named.zip");
    fs::write(&zip_ext, b"not-zip").expect("zip name");
    assert_eq!(
        ArchiveFormat::detect(&zip_ext).expect("detect"),
        Some(ArchiveFormat::Zip)
    );

    let text = parent.join("notes.txt");
    let mut file = fs::File::create(&text).expect("text");
    file.write_all(b"hello world").expect("write");
    assert_eq!(ArchiveFormat::detect(&text).expect("detect"), None);
}
