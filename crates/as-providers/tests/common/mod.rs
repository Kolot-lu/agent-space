//! Shared helpers for as-providers integration tests.

use std::path::{Path, PathBuf};

/// Writes a stub that prints `version` when invoked with `--version`.
///
/// On Windows the stub is a `.cmd` file (`CreateProcess` cannot run shebang scripts).
/// On Unix it is a `#!/bin/sh` script with mode `0o755`.
pub(crate) fn write_version_stub(dir: &Path, name: &str, version: &str) -> PathBuf {
    #[cfg(windows)]
    {
        let stub = dir.join(format!("{name}.cmd"));
        let content = format!(
            "@echo off\r\nif \"%1\"==\"--version\" (\r\n  echo {version}\r\n  exit /b 0\r\n)\r\nexit /b 1\r\n"
        );
        std::fs::write(&stub, content).expect("write stub");
        stub
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let stub = dir.join(name);
        let content = format!(
            "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo {version}; exit 0; fi\nexit 1\n"
        );
        std::fs::write(&stub, content).expect("write stub");
        let mut perms = std::fs::metadata(&stub).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&stub, perms).unwrap();
        stub
    }
}
