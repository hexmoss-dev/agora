use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read},
    path::Path,
};

#[cfg(target_os = "linux")]
use std::os::unix::fs::OpenOptionsExt;

/// Caps small state and systemd drop-in reads so a corrupted or adversarial
/// file cannot exhaust memory.
pub(crate) const MAX_SYS_READ_BYTES: u64 = 64 * 1024;

/// Linux `O_NONBLOCK` flag so opening a FIFO returns immediately before `fstat` rejects it.
#[cfg(target_os = "linux")]
const O_NONBLOCK: i32 = {
    #[cfg(any(target_arch = "mips", target_arch = "mips64"))]
    {
        0x0080
    }
    #[cfg(any(target_arch = "sparc", target_arch = "sparc64"))]
    {
        0x4000
    }
    #[cfg(not(any(
        target_arch = "mips",
        target_arch = "mips64",
        target_arch = "sparc",
        target_arch = "sparc64"
    )))]
    {
        0o4000
    }
};

pub(crate) fn read_text(path: &Path) -> io::Result<String> {
    read_text_bounded(path, MAX_SYS_READ_BYTES)
}

pub(crate) fn read_optional_text(path: &Path) -> Option<String> {
    match read_text(path) {
        Ok(text) => Some(text),
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                tracing::warn!("could not read {}: {error}", path.display());
            }
            None
        }
    }
}

pub(crate) fn open_regular_nonblocking(path: &Path) -> io::Result<(File, fs::Metadata)> {
    let mut open = OpenOptions::new();
    open.read(true);
    #[cfg(target_os = "linux")]
    open.custom_flags(O_NONBLOCK);
    let file = open.open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} is not a regular file", path.display()),
        ));
    }
    Ok((file, metadata))
}

pub(crate) fn read_bytes_bounded(path: &Path, max_bytes: u64) -> io::Result<Vec<u8>> {
    let (file, metadata) = open_regular_nonblocking(path)?;
    if metadata.len() > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} exceeds {max_bytes} bytes", path.display()),
        ));
    }
    let initial_cap = usize::try_from(metadata.len().min(max_bytes)).unwrap_or(0);
    let mut bytes = Vec::with_capacity(initial_cap);
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} exceeds {max_bytes} bytes", path.display()),
        ));
    }
    Ok(bytes)
}

fn read_text_bounded(path: &Path, max_bytes: u64) -> io::Result<String> {
    let bytes = read_bytes_bounded(path, max_bytes)?;
    String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

#[cfg(test)]
pub(crate) mod tests;
