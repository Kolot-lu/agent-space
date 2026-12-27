//! What a command works on: its checkout, the folders it names and its signature.

use kas_domain::CommandClass;
use sha2::{Digest, Sha256};
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// Stands for the checkout root in a signature, so copies of a checkout share history.
const ROOT: &str = "\u{1}checkout";
/// A command naming one of these may write its build output anywhere.
const BUILD_DIR_WORDS: [&str; 4] = [
    "CARGO_TARGET_DIR",
    "CARGO_BUILD_TARGET_DIR",
    "--target-dir",
    "build.target-dir",
];

/// Checkout and words of one command.
#[derive(Debug, Clone)]
pub(super) struct Footprint {
    /// The git checkout holding the working directory, as written and resolved. Empty when
    /// there is none, so what the command shares with others cannot be told.
    roots: Vec<String>,
    /// Argv and `key=value` environment pairs.
    words: Vec<String>,
    relative_cwd: PathBuf,
}

impl Footprint {
    pub(super) fn of(cwd: &Path, argv: &[String], env: &[(String, String)]) -> Self {
        let checkout = cwd.ancestors().find(|dir| dir.join(".git").exists());
        let mut roots = Vec::new();
        if let Some(root) = checkout {
            roots.push(root.to_string_lossy().into_owned());
            if let Ok(resolved) = std::fs::canonicalize(root) {
                let resolved = resolved.to_string_lossy().into_owned();
                if !roots.contains(&resolved) {
                    roots.push(resolved);
                }
            }
        }
        let mut env: Vec<String> = env
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        env.sort();
        let relative_cwd = checkout
            .and_then(|root| cwd.strip_prefix(root).ok())
            .unwrap_or(cwd)
            .to_path_buf();
        Self {
            roots,
            words: argv.iter().cloned().chain(env).collect(),
            relative_cwd,
        }
    }

    /// Hash of everything that must be equal for two runs to be the same command.
    pub(super) fn signature(
        &self,
        class: CommandClass,
        argv_len: usize,
        secret_names: &[String],
    ) -> String {
        let mut names = secret_names.to_vec();
        names.sort();
        let mut hasher = Sha256::new();
        let mut field = |value: &str| {
            hasher.update(value.len().to_le_bytes());
            hasher.update(value.as_bytes());
        };
        field(&format!("{class:?}"));
        field(&self.relative_cwd.to_string_lossy());
        // Where the argv ends, so a word cannot move between argv and environment.
        field(&argv_len.to_string());
        for word in &self.words {
            field(&self.without_roots(word));
        }
        for name in &names {
            field(name);
        }
        hasher
            .finalize()
            .iter()
            .fold(String::new(), |mut hex, byte| {
                let _ = write!(hex, "{byte:02x}");
                hex
            })
    }

    /// Whether both checkouts are known and different, and neither command reaches into the
    /// other one or moves its build folder.
    pub(super) fn separate_from(&self, other: &Self) -> bool {
        !self.roots.is_empty()
            && !other.roots.is_empty()
            && !self.roots.iter().any(|root| other.roots.contains(root))
            && !self.moves_build_dir()
            && !other.moves_build_dir()
            && !self.names(other)
            && !other.names(self)
    }

    fn moves_build_dir(&self) -> bool {
        self.words
            .iter()
            .any(|word| BUILD_DIR_WORDS.iter().any(|named| word.contains(named)))
    }

    /// Whether a word holds a path into `other`'s checkout.
    fn names(&self, other: &Self) -> bool {
        self.words.iter().any(|word| {
            // A checkout inside the other one: its own paths are not the other's.
            let nested = self.roots.iter().any(|own| {
                other
                    .roots
                    .iter()
                    .any(|root| Path::new(own).starts_with(root))
            });
            let word = if nested {
                self.without_roots(word)
            } else {
                word.clone()
            };
            other.roots.iter().any(|root| holds_path(&word, root))
        })
    }

    fn without_roots(&self, word: &str) -> String {
        let mut word = word.to_owned();
        let mut roots: Vec<&String> = self.roots.iter().collect();
        // Longest first: one form of a root may contain the other.
        roots.sort_by_key(|root| std::cmp::Reverse(root.len()));
        for root in roots {
            word = word.replace(root.as_str(), ROOT);
        }
        word
    }
}

/// Whether `text` holds `path` or something below it, not a longer name starting the same.
fn holds_path(text: &str, path: &str) -> bool {
    text.match_indices(path).any(|(at, _)| {
        text[at + path.len()..]
            .chars()
            .next()
            .is_none_or(|next| !(next.is_alphanumeric() || matches!(next, '-' | '_' | '.')))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &[&str]) -> Vec<String> {
        text.iter().map(|word| (*word).to_owned()).collect()
    }

    fn checkout(dir: &Path, name: &str) -> PathBuf {
        let root = dir.join(name);
        std::fs::create_dir_all(root.join("app")).expect("dirs");
        std::fs::write(root.join(".git"), "gitdir: elsewhere").expect("git file");
        root
    }

    fn of(cwd: &Path, argv: &[&str]) -> Footprint {
        Footprint::of(cwd, &words(argv), &[])
    }

    fn signature(footprint: &Footprint) -> String {
        footprint.signature(CommandClass::Test, 1, &[])
    }

    #[test]
    fn copies_of_a_checkout_share_a_signature_and_other_words_do_not() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (one, two) = (checkout(dir.path(), "one"), checkout(dir.path(), "two"));
        let in_one = of(&one.join("app"), &[&format!("lint {}", one.display())]);
        let in_two = of(&two.join("app"), &[&format!("lint {}", two.display())]);
        assert_eq!(signature(&in_one), signature(&in_two));
        let other_words = of(&two.join("app"), &["lint ."]);
        assert_ne!(signature(&in_one), signature(&other_words));
        let other_folder = of(&two, &[&format!("lint {}", two.display())]);
        assert_ne!(signature(&in_one), signature(&other_folder));
    }

    #[test]
    fn only_different_checkouts_with_their_own_build_folders_are_separate() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (one, two) = (checkout(dir.path(), "one"), checkout(dir.path(), "two"));
        let check = of(&one.join("app"), &["check"]);
        assert!(check.separate_from(&of(&two, &["test"])));
        assert!(!check.separate_from(&of(&one, &["test"])));
        assert!(!check.separate_from(&of(dir.path(), &["test"])));
        assert!(!check.separate_from(&of(&two, &["CARGO_TARGET_DIR=/x cargo test"])));
        let reaching = format!("cd {}/app && check", one.display());
        assert!(!check.separate_from(&of(&two, &[&reaching])));
    }

    #[test]
    fn a_checkout_inside_another_may_name_its_own_paths() {
        let dir = tempfile::tempdir().expect("tempdir");
        let outer = checkout(dir.path(), "outer");
        let inner = checkout(&outer, "inner");
        let own = format!("lint {}/app", inner.display());
        assert!(of(&inner, &[&own]).separate_from(&of(&outer, &["test"])));
        let out = format!("lint {}/app", outer.display());
        assert!(!of(&inner, &[&out]).separate_from(&of(&outer, &["test"])));
    }

    #[test]
    fn a_longer_name_is_another_folder() {
        assert!(holds_path("cd /w/one && x", "/w/one"));
        assert!(holds_path("/w/one/app", "/w/one"));
        assert!(!holds_path("/w/one-two", "/w/one"));
    }
}
