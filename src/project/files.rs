use super::{Error, problem};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) fn directory(path: &Path) -> Result<(), Error> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() {
        return Err(problem(format!("expected directory: {}", path.display())));
    }
    Ok(())
}

pub(super) fn regular(path: &Path) -> Result<fs::Metadata, Error> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() {
        return Err(problem(format!(
            "expected regular file: {}",
            path.display()
        )));
    }
    Ok(metadata)
}

pub(super) fn unoccupied(path: &Path) -> Result<(), Error> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
        Ok(_) => Err(problem(format!(
            "already exists: {}; preserve or move it before retrying",
            path.display()
        ))),
    }
}

pub(super) fn text(path: &Path) -> Result<String, Error> {
    regular(path)?;
    fs::read_to_string(path).map_err(|error| problem(format!("{}: {error}", path.display())))
}

struct RemoveFile(PathBuf);

impl Drop for RemoveFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub(super) struct EditLock {
    // Drop the handle before removing the lock path on Windows.
    _file: File,
    _cleanup: RemoveFile,
}

impl EditLock {
    pub(super) fn acquire(root: &Path) -> Result<Self, Error> {
        let directory_path = root.join(".aoc");
        match fs::create_dir(&directory_path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                directory(&directory_path)?
            }
            Err(error) => return Err(error.into()),
        }
        let path = directory_path.join("project-edit.lock");
        let file = OpenOptions::new().write(true).create_new(true).open(&path)
            .map_err(|error| problem(format!(
                "{}: {error}; if a previous cargo aoc process was interrupted, remove the stale lock after it exits",
                path.display()
            )))?;

        Ok(Self {
            _file: file,
            _cleanup: RemoveFile(path),
        })
    }
}

pub(super) fn replace(path: &Path, contents: &str) -> Result<(), Error> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let permissions = regular(path)?.permissions();
    let parent = path
        .parent()
        .ok_or_else(|| problem("file has no parent directory"))?;
    let (mut file, pending) = loop {
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let temporary = parent.join(format!(".aoc-edit-{}-{sequence}.tmp", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => break (file, RemoveFile(temporary)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    };
    file.write_all(contents.as_bytes())?;
    file.set_permissions(permissions)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&pending.0, path)?;
    Ok(())
}

#[derive(Default)]
pub(super) struct Creation {
    paths: Vec<(PathBuf, bool)>,
}

impl Creation {
    pub(super) fn directory(&mut self, path: PathBuf) -> Result<(), Error> {
        fs::create_dir(&path).map_err(|error| problem(format!("{}: {error}", path.display())))?;
        self.paths.push((path, true));
        Ok(())
    }

    pub(super) fn file(&mut self, path: PathBuf, text: &str) -> Result<(), Error> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| problem(format!("{}: {error}", path.display())))?;
        self.paths.push((path, false));
        file.write_all(text.as_bytes())?;
        Ok(())
    }

    pub(super) fn finish(mut self) {
        self.paths.clear();
    }
}

impl Drop for Creation {
    fn drop(&mut self) {
        for (path, directory) in self.paths.iter().rev() {
            if *directory {
                let _ = fs::remove_dir(path);
            } else {
                let _ = fs::remove_file(path);
            }
        }
    }
}
