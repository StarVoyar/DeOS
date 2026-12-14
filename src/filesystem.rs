const MAX_FILES: usize = 16;
const MAX_PATH: usize = 64;
const MAX_FILE_SIZE: usize = 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FsError {
    InvalidPath,
    PathTooLong,
    FileTooLarge,
    NoSpace,
    NotFound,
}

#[derive(Clone, Copy)]
struct File {
    path: [u8; MAX_PATH],
    path_len: usize,
    contents: [u8; MAX_FILE_SIZE],
    contents_len: usize,
    occupied: bool,
}

impl File {
    const EMPTY: Self = Self {
        path: [0; MAX_PATH],
        path_len: 0,
        contents: [0; MAX_FILE_SIZE],
        contents_len: 0,
        occupied: false,
    };

    fn path(&self) -> &[u8] {
        &self.path[..self.path_len]
    }

    fn contents(&self) -> &[u8] {
        &self.contents[..self.contents_len]
    }
}

pub struct RamFs {
    files: [File; MAX_FILES],
}

impl RamFs {
    pub const fn new() -> Self {
        Self {
            files: [File::EMPTY; MAX_FILES],
        }
    }

    pub fn write(&mut self, path: &[u8], contents: &[u8]) -> Result<(), FsError> {
        validate_path(path)?;
        if path.len() > MAX_PATH {
            return Err(FsError::PathTooLong);
        }
        if contents.len() > MAX_FILE_SIZE {
            return Err(FsError::FileTooLarge);
        }

        let index = self
            .files
            .iter()
            .position(|file| file.occupied && file.path() == path)
            .or_else(|| self.files.iter().position(|file| !file.occupied))
            .ok_or(FsError::NoSpace)?;

        let file = &mut self.files[index];
        file.path[..path.len()].copy_from_slice(path);
        file.path_len = path.len();
        file.contents[..contents.len()].copy_from_slice(contents);
        file.contents_len = contents.len();
        file.occupied = true;
        Ok(())
    }

    pub fn read(&self, path: &[u8]) -> Result<&[u8], FsError> {
        self.files
            .iter()
            .find(|file| file.occupied && file.path() == path)
            .map(File::contents)
            .ok_or(FsError::NotFound)
    }

    pub fn files(&self) -> impl Iterator<Item = &[u8]> {
        self.files
            .iter()
            .filter(|file| file.occupied)
            .map(File::path)
    }
}

impl Default for RamFs {
    fn default() -> Self {
        Self::new()
    }
}

fn validate_path(path: &[u8]) -> Result<(), FsError> {
    if path.len() < 2
        || path[0] != b'/'
        || path.ends_with(b"/")
        || path.windows(2).any(|window| window == b"//")
        || path.iter().any(|byte| *byte < 0x20 || *byte == 0x7f)
        || path[1..]
            .split(|byte| *byte == b'/')
            .any(|segment| segment == b"." || segment == b"..")
    {
        return Err(FsError::InvalidPath);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{FsError, RamFs};

    #[test]
    fn writes_overwrites_reads_and_lists_files() {
        let mut fs = RamFs::new();
        fs.write(b"/hello.txt", b"first").unwrap();
        fs.write(b"/hello.txt", b"updated").unwrap();
        fs.write(b"/other", b"").unwrap();
        assert_eq!(fs.read(b"/hello.txt"), Ok(&b"updated"[..]));
        assert_eq!(fs.read(b"/other"), Ok(&b""[..]));
        assert_eq!(fs.files().count(), 2);
    }

    #[test]
    fn rejects_invalid_paths_and_unbounded_files() {
        let mut fs = RamFs::new();
        assert_eq!(fs.write(b"relative", b"x"), Err(FsError::InvalidPath));
        assert_eq!(fs.write(b"/a/../b", b"x"), Err(FsError::InvalidPath));
        assert_eq!(fs.read(b"/missing"), Err(FsError::NotFound));
        assert_eq!(fs.write(b"/large", &[0; 1025]), Err(FsError::FileTooLarge));
    }
}
