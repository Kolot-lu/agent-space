#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::Version;

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

#[test]
fn parses_and_prints_plain_versions() {
    assert_eq!(v("1.2.3").to_string(), "1.2.3");
    assert_eq!(v("0.0.0").to_string(), "0.0.0");
    assert_eq!(
        v("10.20.30"),
        Version {
            major: 10,
            minor: 20,
            patch: 30
        }
    );
}

#[test]
fn rejects_everything_but_three_plain_numbers() {
    for bad in [
        "",
        "1",
        "1.2",
        "1.2.3.4",
        "v1.2.3",
        "1.2.3-beta.1",
        "1.2.3+build",
        "1.2.x",
        "1..3",
        " 1.2.3",
        "1.2.3 ",
        "+1.2.3",
        "-1.2.3",
        "01.2.3",
        "1.02.3",
        "1.2.03",
        "99999999999999999999.0.0",
    ] {
        assert!(Version::parse(bad).is_err(), "{bad:?} must be rejected");
    }
}

#[test]
fn compares_numerically_not_as_text() {
    assert!(v("1.10.0") > v("1.9.9"));
    assert!(v("2.0.0") > v("1.99.99"));
    assert!(v("1.2.10") > v("1.2.9"));
    assert_eq!(v("1.2.3"), v("1.2.3"));
    assert!(v("0.0.0") < v("0.0.1"));
}
