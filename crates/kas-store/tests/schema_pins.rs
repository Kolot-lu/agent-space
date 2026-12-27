//! Pinned migration SQL hashes and the missing-fixture guard.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use hex::encode as hex_encode;
use kas_store::{LATEST, version_sql};
use sha2::{Digest, Sha256};

#[test]
fn sha256_abc_hex_is_stable() {
    assert_eq!(
        hex_encode(Sha256::digest(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

/// Pinned SHA-256 of every shipped `Vn` SQL text. Editing an old migration must fail this test
/// (add a new version instead).
fn pinned_migration_hashes() -> Vec<(&'static str, &'static str)> {
    let mut hashes = pinned_hashes_v1_to_v12().to_vec();
    hashes.extend_from_slice(pinned_hashes_v13_to_latest());
    hashes.extend_from_slice(pinned_hashes_v37_on());
    hashes
}

fn pinned_hashes_v1_to_v12() -> &'static [(&'static str, &'static str)] {
    &[
        (
            "V1",
            "81aed91d85a04efcbb3c0e47e6d098b11d01239674919128639213ef5a976946",
        ),
        (
            "V2",
            "c1b9e33b93d9d8315c5c115856386869a14b682dc3baba9575a4d02a6d752217",
        ),
        (
            "V3",
            "0dd6237a3e2d8c03028662221283470a0f8d64d3c8577a5dc2341bf970924cfb",
        ),
        (
            "V4",
            "b3fe89de67e151f9d746a11264fd6ad8bac4936beb97f25fc70c46b0321d4b53",
        ),
        (
            "V5",
            "a6a3a50d05bb8d176be6bcb7a0771caa8240bb5a837ef6e63056ac106a46c332",
        ),
        (
            "V6",
            "a3c92ffc270078c84147c1d346f92ef30eab61c25f076f2511950d5570115b08",
        ),
        (
            "V7",
            "4d57b890dc4ed0b7aa6796ddad3d9800b384fa5cdfdcf8aff90a3878530f1f51",
        ),
        (
            "V8",
            "dd307e46dd71d51814fcd0df9d1d22b6212a92c5b672d3bf47e5a5f033483aa6",
        ),
        (
            "V9",
            "b776257099fc320ea4e72c2ddc23bb29347e7375f09245dd907be4ae627b663c",
        ),
        (
            "V10",
            "1771cdb3ae0aca7ec5053f26a7f7551639acf66a03871260c4ebb67d6e2088b2",
        ),
        (
            "V11",
            "cabd08436060fec479c30beaa6ddf6806329d7fbb20f12ab9916be27b64ba644",
        ),
        (
            "V12",
            "cbd4df7ca66be341885369d50d1ce5a39dcedaf6cca6e9c224204e8a5fff55cb",
        ),
    ]
}

fn pinned_hashes_v13_to_latest() -> &'static [(&'static str, &'static str)] {
    &[
        (
            "V13",
            "4b6055c74462c69b49d829678f70f0d4b59c4b06ca833149c2aaf13909a19dc3",
        ),
        (
            "V14",
            "433f6cbd3042ed17d8326b2f9dd0469941d0d85bcebf44c3843954e0a4910d9b",
        ),
        (
            "V15",
            "e8df677e07cf28ac8e15d9346d3bb5fc8ec2a7548c6621b328dca67fd48ddecc",
        ),
        (
            "V16",
            "cf011772dcac0b7421c2089bf0d9fd2111218260533827822fde4d6632ab074a",
        ),
        (
            "V17",
            "7a8cd725d4cbe88e299d12fa278b93689da7337fe56a934c3d7a59f89309448c",
        ),
        (
            "V18",
            "efacee1446ce4762d618829f7e5b0fb00f9c5faf32cc18a2972e775532288242",
        ),
        (
            "V19",
            "27a1e9c4da71d82b43e0922b7f658ad548b1b637b40d3121358d1790ad78fec8",
        ),
        (
            "V20",
            "750d3f037d729d744fec69fec8b1e1c1ee6f0e12769661982dac548391e09069",
        ),
        (
            "V21",
            "3edfe8ad98a91d1d6c63310ca242ce1b5d82a9d3c302ab1b9d86cab049eb8d7e",
        ),
        (
            "V22",
            "96e4a12bf640c4cdefbb647640a71b62ec293975ed9584ddf2b51d382972c6aa",
        ),
        (
            "V23",
            "7d5f3c943c9bf5312acff16a23da8d10c7395a7e3e5872a8ff43c60da30c5908",
        ),
        (
            "V24",
            "249b1acb51479a61e9d7e6c871049b4981cd8bcf9bec72bc1994bff7eee6da79",
        ),
        (
            "V25",
            "a19894417e4d5b40d2e411de661c9edd684784712f8624cd7337ed14db602e91",
        ),
        (
            "V26",
            "b532712861d476442c406563c9f4a9eaa15331a3eabd20de077a59b4b2356103",
        ),
        (
            "V27",
            "ea577336b96e0a5bfaaf0e8a1e3eb5cca008fcfe811e0afdf110cb5c5d8efe7f",
        ),
        (
            "V28",
            "d0bcf5b470ab116660b93f3c0e6a2e6633066d2a1a53b31363ec7459432542d6",
        ),
        (
            "V29",
            "d284b91d4da0414cae18af001fb24ef2d8f8f5eb7fb4c13fa6a8a87873cf8ecb",
        ),
        (
            "V30",
            "b270bbb376a7870ce74118d71b975eddb08a16585e5ba33e1d3d047b757b7ddc",
        ),
        (
            "V31",
            "64cc2c0e799c77c32c0defe6045bab6da172fc70431fc6a1ed51cc1f0f41babc",
        ),
        (
            "V32",
            "03c509c7e9cac3a0fe5fc88bfa4bdcaf5fa11cb1bc567386df18e4ff1767a981",
        ),
        (
            "V33",
            "e058945fc699d5e386beca6dad813dba4d1baf825ec0cbc2e16c86dbb2833b98",
        ),
        (
            "V34",
            "8901bfa9d23fa7c7dcfaeed53c9a9fa67745a38b8b5d3d8d32ea7d9307c5e26c",
        ),
        (
            "V35",
            "9caf34cea70b07e4d425f36b3b15161e42bd58e1ad2e06524cae44b8d0f4fe05",
        ),
        (
            "V36",
            "09027d36d7f2ff1c0688b4a505efd155e7a73351a799629742c01a3788cb03b2",
        ),
    ]
}

fn pinned_hashes_v37_on() -> &'static [(&'static str, &'static str)] {
    &[
        (
            "V37",
            "da246f9716e26dc5051d7a4fde11ce81000770ecfcc78d2661831dec97897a59",
        ),
        (
            "V38",
            "c9af4603240aa46a294f9b2f50c866e791668d4932417b6a5c10335516adb016",
        ),
        (
            "V39",
            "265c7ab5db9d10bcf26d673dc368dfc29d686beeb91fa7820eeb42b5d1b6d4f2",
        ),
        (
            "V40",
            "983d72719a534e31007c2067095af00c61561622a8edf2e2ba42b2b9494bfe73",
        ),
        (
            "V41",
            "c041a632bcbe294e0ff4d30f08d396d484553e9e1d9717a94cc3baad8cfe19f6",
        ),
        (
            "V42",
            "d8caa5c8a10336ff51483d848c3c9b701c9ace22438f263d9f3fe58654b691e8",
        ),
        (
            "V43",
            "fb6890a10073a212eae5b087b5000fd2556c8ccbe3aa98c25447e35d80d625c4",
        ),
        (
            "V44",
            "9a826b0624cf86cc0cbed252e9cdd60cb7fc7aac8cb9d7e3c3e41cb06dba5ac1",
        ),
        (
            "V45",
            "700e980f3032a289b686f4423ddea0cc8bbf4e9e9cae45df3f7fcf534a3084d7",
        ),
        (
            "V46",
            "c88c622e927a249818a8a319b124f1619cc413adfad916c65b619d75383b1747",
        ),
    ]
}

#[test]
fn migration_sql_hashes_are_pinned() {
    let expected = pinned_migration_hashes();
    let actual = version_sql();
    assert_eq!(
        actual.len(),
        expected.len(),
        "version_sql length changed; update pinned hashes and add a fixture"
    );
    for ((name, sql), (exp_name, exp_hash)) in actual.iter().zip(expected.iter()) {
        assert_eq!(name, exp_name);
        let got = hex_encode(Sha256::digest(sql.as_bytes()));
        assert_eq!(
            got, *exp_hash,
            "migration {name} SQL changed; add a new version instead of editing a shipped migration"
        );
    }
}

#[test]
fn every_schema_version_has_a_fixture_file() {
    for n in 1..=LATEST {
        let path = common::fixture_path(n);
        assert!(
            path.is_file(),
            "missing schema fixture for v{n}: {}",
            path.display()
        );
    }
}
