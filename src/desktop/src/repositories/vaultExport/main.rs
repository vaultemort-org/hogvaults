use super::*;

pub fn write(path: &Path, content: &[u8]) -> io::Result<()> {
    let directory = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut file = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o600))
        .tempfile_in(directory)?;

    file.write_all(content)?;
    file.as_file().sync_all()?;
    file.persist(path)?;

    Ok(())
}
