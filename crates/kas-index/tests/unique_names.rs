//! Qualified symbol names stay unique within one file (they key the stored code map).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::CodeIndexer;
use kas_domain::BlobHash;
use kas_index::TreeSitterIndexer;
use std::collections::BTreeSet;

fn qualified(path: &str, source: &str) -> Vec<String> {
    let indexer = TreeSitterIndexer::new().expect("indexer");
    let blob = BlobHash::new("dddddddddddddddddddddddddddddddddddddddd").expect("blob");
    indexer
        .index_file(path, source, blob)
        .expect("index")
        .expect("supported")
        .symbols
        .into_iter()
        .map(|symbol| symbol.qualified)
        .collect()
}

fn assert_unique(path: &str, source: &str) -> Vec<String> {
    let names = qualified(path, source);
    let distinct: BTreeSet<&String> = names.iter().collect();
    assert_eq!(distinct.len(), names.len(), "{path}: {names:?}");
    names
}

#[test]
fn rust_trait_methods_of_one_type_name_their_trait() {
    let names = assert_unique(
        "src/item.rs",
        "use std::fmt;\nstruct X;\n\
         impl fmt::Display for X { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { Ok(()) } }\n\
         impl fmt::Debug for X { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { Ok(()) } }\n\
         impl From<u8> for X { fn from(_: u8) -> Self { X } }\n\
         impl From<u16> for X { fn from(_: u16) -> Self { X } }\n\
         impl X { fn new() -> Self { X } }\n",
    );
    for expected in [
        "item::<X as fmt::Display>::fmt",
        "item::<X as fmt::Debug>::fmt",
        "item::<X as From<u8>>::from",
        "item::<X as From<u16>>::from",
        "item::X::new",
    ] {
        assert!(
            names.iter().any(|name| name == expected),
            "{expected} in {names:?}"
        );
    }
}

#[test]
fn rust_cfg_twins_and_generic_impls_get_numbered() {
    let names = assert_unique(
        "src/os.rs",
        "#[cfg(unix)]\nfn open() {}\n#[cfg(windows)]\nfn open() {}\n\
         struct A<T>(T);\nimpl A<u8> { fn get(&self) {} }\nimpl A<u16> { fn get(&self) {} }\n",
    );
    assert!(names.contains(&"os::open".to_owned()), "{names:?}");
    assert!(names.contains(&"os::open#2".to_owned()), "{names:?}");
    assert!(names.contains(&"os::A::get#2".to_owned()), "{names:?}");
}

#[test]
fn python_property_setters_and_redefinitions_are_unique() {
    let names = assert_unique(
        "app/model.py",
        "class S:\n    @property\n    def value(self):\n        return 1\n\
         \x20   @value.setter\n    def value(self, v):\n        pass\n\
         try:\n    def f():\n        pass\nexcept Exception:\n    def f():\n        pass\n",
    );
    assert!(names.contains(&"S.value".to_owned()), "{names:?}");
    assert!(names.contains(&"S.value#2".to_owned()), "{names:?}");
}

#[test]
fn typescript_overloads_accessors_and_merged_interfaces_are_unique() {
    let names = assert_unique(
        "src/parse.ts",
        "export function p(a: string): number;\nexport function p(a: number): number;\n\
         export function p(a: any): number { return 1; }\n\
         class W {\n  get x(): number { return 1; }\n  set x(v: number) {}\n}\n\
         interface I { a(): void }\ninterface I { b(): void }\n",
    );
    for expected in ["p", "p#2", "p#3", "W.x", "W.x#2", "I", "I#2"] {
        assert!(
            names.iter().any(|name| name == expected),
            "{expected} in {names:?}"
        );
    }
}

#[test]
fn javascript_redefinitions_are_unique() {
    assert_unique(
        "src/pick.js",
        "if (x) { var f = () => 1; } else { var f = () => 2; }\n",
    );
}
