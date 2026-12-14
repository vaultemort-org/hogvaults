use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::utils::api_error::ApiError;

pub fn write_atomic(path: &Path, bytes: &[u8], mode: u32) -> Result<(), ApiError> {
    let directory = path.parent().expect("file path has parent directory");
    fs::create_dir_all(directory).map_err(|error| {
        ApiError::internal(format!("failed to create volume directory: {error}"))
    })?;

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock after unix epoch")
        .as_nanos();
    let file_name = path
        .file_name()
        .expect("file path has file name")
        .to_string_lossy();
    let temp_path = directory.join(format!(".{file_name}.tmp-{nanos}"));

    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&temp_path)
        .map_err(|error| ApiError::internal(format!("failed to open temp file: {error}")))?;
    write_and_sync(file, bytes)?;

    fs::rename(&temp_path, path)
        .map_err(|error| ApiError::internal(format!("failed to replace file: {error}")))?;

    Ok(())
}

// support
fn write_and_sync(mut file: fs::File, bytes: &[u8]) -> Result<(), ApiError> {
    file.write_all(bytes)
        .map_err(|error| ApiError::internal(format!("failed to write temp file: {error}")))?;
    file.sync_all()
        .map_err(|error| ApiError::internal(format!("failed to flush temp file: {error}")))?;

    Ok(())
}
