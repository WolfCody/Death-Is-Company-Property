//! Replace a single app-private record without truncating the previous version.
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

/// The app event loop is the sole writer for each path.
pub(crate) fn replace(path: &Path, contents: &str) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let result = (|| {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(contents.as_bytes())?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_rename_removes_only_temporary_file() {
        let dir = std::env::temp_dir().join(format!("company-replace-{}", std::process::id()));
        let path = dir.join("record");
        fs::create_dir_all(&path).unwrap();
        assert!(replace(&path, "data").is_err());
        assert!(path.is_dir());
        assert!(!path.with_extension("tmp").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
