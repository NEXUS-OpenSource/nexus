//! Open regular files relative to the project that authorized the read. Cached
//! index paths can outlive the directory entries from which they were discovered.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Component, Path};

pub struct ProjectFiles {
    #[cfg(unix)]
    root: File,
    #[cfg(windows)]
    root: std::path::PathBuf,
}

impl ProjectFiles {
    pub fn new(root: &Path) -> io::Result<Self> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            let root = File::options().read(true).custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW).open(root)?;
            Ok(Self { root })
        }
        #[cfg(windows)]
        {
            Ok(Self { root: root.canonicalize()? })
        }
    }

    pub fn open(&self, relative: &Path) -> io::Result<File> {
        if relative.as_os_str().is_empty() || !relative.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Expected a project-relative file path"));
        }
        let file = self.open_relative(relative)?;
        if !file.metadata()?.is_file() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Expected a regular project file"));
        }
        Ok(file)
    }

    #[cfg(unix)]
    fn open_relative(&self, relative: &Path) -> io::Result<File> {
        use std::ffi::CString;
        use std::os::fd::{AsRawFd, FromRawFd};
        use std::os::unix::ffi::OsStrExt;
        let mut parent = None;
        let mut components = relative.components().peekable();
        while let Some(component) = components.next() {
            let name = CString::new(component.as_os_str().as_bytes())?;
            let directory = parent.as_ref().unwrap_or(&self.root);
            let mut flags = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK;
            if components.peek().is_some() {
                flags |= libc::O_DIRECTORY;
            }
            // SAFETY: directory stays open for the call, name is terminated, and no creation flags are set.
            let fd = unsafe { libc::openat(directory.as_raw_fd(), name.as_ptr(), flags) };
            if fd == -1 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: openat returned a new descriptor owned exclusively by this File.
            parent = Some(unsafe { File::from_raw_fd(fd) });
        }
        parent.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Missing file name"))
    }

    #[cfg(windows)]
    fn open_relative(&self, relative: &Path) -> io::Result<File> {
        use std::ffi::OsString;
        use std::os::windows::{ffi::OsStringExt, io::AsRawHandle};
        use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;
        let path = self.root.join(relative).canonicalize()?;
        let outside = || io::Error::new(io::ErrorKind::PermissionDenied, "Path is outside the project");
        if !path.starts_with(&self.root) {
            return Err(outside());
        }
        let file = File::open(path)?;
        // Check the object actually opened in case a reparse point changed during the open.
        let mut buffer = vec![0u16; 512];
        loop {
            // SAFETY: file owns a live handle and buffer has space for its reported length.
            let n = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), buffer.as_mut_ptr(), buffer.len() as u32, 0) } as usize;
            if n == 0 {
                return Err(io::Error::last_os_error());
            }
            if n < buffer.len() {
                if !Path::new(&OsString::from_wide(&buffer[..n])).starts_with(&self.root) {
                    return Err(outside());
                }
                return Ok(file);
            }
            buffer.resize(n + 1, 0);
        }
    }

    pub fn text(&self, relative: &Path, limit: u64) -> Option<String> {
        self.read_text(relative, limit).ok()
    }

    /// The file as text, or why it is not text NEXUS can use.
    pub fn read_text(&self, relative: &Path, limit: u64) -> Result<String, Skip> {
        let file = self.open(relative).map_err(Skip::Unreadable)?;
        if file.metadata().map_err(Skip::Unreadable)?.len() > limit {
            return Err(Skip::TooLarge);
        }
        let mut bytes = Vec::new();
        file.take(limit + 1).read_to_end(&mut bytes).map_err(Skip::Unreadable)?;
        if bytes.len() as u64 > limit {
            return Err(Skip::TooLarge);
        }
        if bytes.iter().take(8000).any(|b| *b == 0) {
            return Err(Skip::Binary);
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// Why a file was not read as text.
#[derive(Debug)]
pub enum Skip {
    TooLarge,
    Binary,
    Unreadable(io::Error),
}

impl ProjectFiles {}
