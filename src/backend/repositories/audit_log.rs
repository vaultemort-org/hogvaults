use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

const MAX_SCAN_BYTES: u64 = 32 * 1024 * 1024;

pub(crate) struct RecentAuditLog {
    pub(crate) bytes: Vec<u8>,
    pub(crate) is_truncated: bool,
}

pub(crate) fn read_recent(path: &Path) -> io::Result<RecentAuditLog> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    let start = length.saturating_sub(MAX_SCAN_BYTES);
    file.seek(SeekFrom::Start(start))?;

    let mut bytes = Vec::with_capacity((length - start) as usize);
    file.take(length - start).read_to_end(&mut bytes)?;

    Ok(RecentAuditLog {
        bytes,
        is_truncated: start > 0,
    })
}
