//! Truncated, lying and randomly corrupted archives must not panic.

use super::support::{
    assert_isolated, tar_file, work_dir, write_tar, write_tar_gz, write_zip, zip_file,
};
use kas_runtime::archive::{ArchiveError, ArchiveFormat, UnpackOptions, unpack};
use std::fs;
use tar::Header;

#[test]
fn tar_size_mismatch_and_truncated_gzip_fail_cleanly() {
    let (root, parent, dest) = work_dir();
    let short = parent.join("short.tar");
    fs::write(&short, tar_claimed_size(100, b"abcd")).expect("short");
    let err = unpack(&short, ArchiveFormat::Tar, &dest, &UnpackOptions::default())
        .expect_err("short data");
    assert!(matches!(
        err,
        ArchiveError::Corrupt(_) | ArchiveError::Io { .. }
    ));
    assert_isolated(root.path(), &parent, &dest, false);

    let dest_long = parent.join("long");
    let long = parent.join("long.tar");
    fs::write(&long, tar_claimed_size(4, &[b'x'; 64])).expect("long");
    let result = unpack(
        &long,
        ArchiveFormat::Tar,
        &dest_long,
        &UnpackOptions::default(),
    );
    assert!(
        result.is_ok()
            || matches!(
                result,
                Err(ArchiveError::Corrupt(_) | ArchiveError::Io { .. })
            )
    );
    if result.is_err() {
        assert!(!dest_long.exists());
    }

    let dest_gz = parent.join("gz");
    let archive = parent.join("ok.tar");
    let tar_bytes = write_tar(&archive, |builder| {
        tar_file(builder, "a.txt", b"hello", 0o644);
    });
    let gz = parent.join("cut.tar.gz");
    write_tar_gz(&gz, &tar_bytes);
    let bytes = fs::read(&gz).expect("gz");
    fs::write(&gz, &bytes[..bytes.len() / 2]).expect("truncate");
    let err = unpack(
        &gz,
        ArchiveFormat::TarGz,
        &dest_gz,
        &UnpackOptions::default(),
    )
    .expect_err("truncated gzip");
    assert!(matches!(
        err,
        ArchiveError::Corrupt(_) | ArchiveError::Io { .. }
    ));
    assert!(!dest_gz.exists());
}

fn tar_claimed_size(claimed: u64, data: &[u8]) -> Vec<u8> {
    let mut header = Header::new_ustar();
    header.set_path("blob.bin").expect("path");
    header.set_size(claimed);
    header.set_mode(0o644);
    header.set_cksum();
    let mut out = header.as_bytes().to_vec();
    out.extend_from_slice(data);
    out
}

#[test]
fn random_byte_flips_never_panic_or_escape() {
    let (_root, parent, _dest) = work_dir();
    let zip_path = parent.join("good.zip");
    write_zip(&zip_path, |zip| {
        zip_file(zip, "nested/a.txt", b"alpha", 0o644);
        zip_file(zip, "nested/b.txt", b"beta", 0o644);
    });
    let tar_path = parent.join("good.tar");
    let tar_bytes = write_tar(&tar_path, |builder| {
        tar_file(builder, "nested/a.txt", b"alpha", 0o644);
    });
    let gz_path = parent.join("good.tar.gz");
    write_tar_gz(&gz_path, &tar_bytes);

    flip_and_unpack(&parent, &zip_path, ArchiveFormat::Zip, 0x00C0_FFEE_u64);
    flip_and_unpack(&parent, &gz_path, ArchiveFormat::TarGz, 0x0BAD_C0DE_u64);
}

fn flip_and_unpack(
    parent: &std::path::Path,
    archive: &std::path::Path,
    format: ArchiveFormat,
    seed: u64,
) {
    let original = fs::read(archive).expect("archive");
    let mut state = seed;
    for round in 0..500 {
        let mut bytes = original.clone();
        if !bytes.is_empty() {
            let span = u64::try_from(bytes.len()).expect("len");
            let index = usize::try_from(xorshift(&mut state) % span).expect("index");
            bytes[index] ^= 0x5A;
        }
        let mutated = parent.join(format!("mut-{round}.bin"));
        fs::write(&mutated, &bytes).expect("mutated");
        let dest = parent.join(format!("dest-{round}"));
        let result = unpack(&mutated, format, &dest, &UnpackOptions::default());
        match result {
            Ok(_) => assert!(dest.is_dir()),
            Err(_) => assert!(!dest.exists()),
        }
        let _ = fs::remove_dir_all(&dest);
        let _ = fs::remove_file(&mutated);
    }
}

fn xorshift(state: &mut u64) -> u64 {
    let mut value = *state;
    value ^= value << 13;
    value ^= value >> 7;
    value ^= value << 17;
    *state = value;
    value
}
