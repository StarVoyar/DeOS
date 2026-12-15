const MAX_FILES: usize = 16;
const MAX_DIRECTORIES: usize = 16;
const MAX_PATH: usize = 64;
const MAX_FILE_SIZE: usize = 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FsError {
    InvalidPath,
    PathTooLong,
    FileTooLarge,
    NoSpace,
    NotFound,
    NotDirectory,
    IsDirectory,
    DirectoryNotEmpty,
    AlreadyExists,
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

#[derive(Clone, Copy)]
struct Directory {
    path: [u8; MAX_PATH],
    path_len: usize,
    occupied: bool,
}

impl Directory {
    const EMPTY: Self = Self {
        path: [0; MAX_PATH],
        path_len: 0,
        occupied: false,
    };

    fn path(&self) -> &[u8] {
        &self.path[..self.path_len]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntryKind {
    File,
    Directory,
}

pub struct Entry<'a> {
    pub name: &'a [u8],
    pub kind: EntryKind,
}

pub struct Entries<'a> {
    filesystem: &'a RamFs,
    parent: [u8; MAX_PATH],
    parent_len: usize,
    index: usize,
    listing_files: bool,
}

impl<'a> Iterator for Entries<'a> {
    type Item = Entry<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if !self.listing_files {
                if self.index == MAX_DIRECTORIES {
                    self.index = 0;
                    self.listing_files = true;
                    continue;
                }

                let directory = &self.filesystem.directories[self.index];
                self.index += 1;
                if !directory.occupied {
                    continue;
                }
                if let Some(name) = child_name(&self.parent[..self.parent_len], directory.path()) {
                    return Some(Entry {
                        name,
                        kind: EntryKind::Directory,
                    });
                }
            } else {
                if self.index == MAX_FILES {
                    return None;
                }

                let file = &self.filesystem.files[self.index];
                self.index += 1;
                if !file.occupied {
                    continue;
                }
                if let Some(name) = child_name(&self.parent[..self.parent_len], file.path()) {
                    return Some(Entry {
                        name,
                        kind: EntryKind::File,
                    });
                }
            }
        }
    }
}

pub struct RamFs {
    files: [File; MAX_FILES],
    directories: [Directory; MAX_DIRECTORIES],
}

impl RamFs {
    pub const fn new() -> Self {
        Self {
            files: [File::EMPTY; MAX_FILES],
            directories: [Directory::EMPTY; MAX_DIRECTORIES],
        }
    }

    pub fn mkdir(&mut self, path: &[u8]) -> Result<(), FsError> {
        validate_path(path)?;
        if self.is_dir(path) {
            return Err(FsError::AlreadyExists);
        }
        if self.find_file(path).is_some() {
            return Err(FsError::AlreadyExists);
        }
        self.validate_parent(path)?;

        let directory = self
            .directories
            .iter_mut()
            .find(|directory| !directory.occupied)
            .ok_or(FsError::NoSpace)?;
        directory.path[..path.len()].copy_from_slice(path);
        directory.path_len = path.len();
        directory.occupied = true;
        Ok(())
    }

    pub fn write(&mut self, path: &[u8], contents: &[u8]) -> Result<(), FsError> {
        validate_path(path)?;
        if path.len() > MAX_PATH {
            return Err(FsError::PathTooLong);
        }
        if contents.len() > MAX_FILE_SIZE {
            return Err(FsError::FileTooLarge);
        }
        if self.is_dir(path) {
            return Err(FsError::IsDirectory);
        }
        self.validate_parent(path)?;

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

    pub fn touch(&mut self, path: &[u8]) -> Result<(), FsError> {
        validate_path(path)?;
        if self.is_dir(path) {
            return Err(FsError::IsDirectory);
        }
        if self.find_file(path).is_some() {
            return Ok(());
        }
        self.write(path, b"")
    }

    pub fn read(&self, path: &[u8]) -> Result<&[u8], FsError> {
        self.find_file(path).map(File::contents).ok_or_else(|| {
            if self.is_dir(path) {
                FsError::IsDirectory
            } else {
                FsError::NotFound
            }
        })
    }

    pub fn remove_file(&mut self, path: &[u8]) -> Result<(), FsError> {
        validate_path(path)?;
        let Some(index) = self
            .files
            .iter()
            .position(|file| file.occupied && file.path() == path)
        else {
            return Err(if self.is_dir(path) {
                FsError::IsDirectory
            } else {
                FsError::NotFound
            });
        };
        self.files[index].occupied = false;
        Ok(())
    }

    pub fn rmdir(&mut self, path: &[u8]) -> Result<(), FsError> {
        validate_path(path)?;
        let Some(index) = self
            .directories
            .iter()
            .position(|directory| directory.occupied && directory.path() == path)
        else {
            return Err(if self.find_file(path).is_some() {
                FsError::NotDirectory
            } else {
                FsError::NotFound
            });
        };

        if self
            .directories
            .iter()
            .any(|directory| directory.occupied && is_child(path, directory.path()))
            || self
                .files
                .iter()
                .any(|file| file.occupied && is_child(path, file.path()))
        {
            return Err(FsError::DirectoryNotEmpty);
        }

        self.directories[index].occupied = false;
        Ok(())
    }

    pub fn is_dir(&self, path: &[u8]) -> bool {
        path == b"/"
            || self
                .directories
                .iter()
                .any(|directory| directory.occupied && directory.path() == path)
    }

    pub fn entries(&self, path: &[u8]) -> Result<Entries<'_>, FsError> {
        validate_directory_path(path)?;
        if !self.is_dir(path) {
            return Err(if self.find_file(path).is_some() {
                FsError::NotDirectory
            } else {
                FsError::NotFound
            });
        }

        let mut parent = [0; MAX_PATH];
        parent[..path.len()].copy_from_slice(path);
        Ok(Entries {
            filesystem: self,
            parent,
            parent_len: path.len(),
            index: 0,
            listing_files: false,
        })
    }

    pub fn files(&self) -> impl Iterator<Item = &[u8]> {
        self.files
            .iter()
            .filter(|file| file.occupied)
            .map(File::path)
    }

    fn find_file(&self, path: &[u8]) -> Option<&File> {
        self.files
            .iter()
            .find(|file| file.occupied && file.path() == path)
    }

    fn validate_parent(&self, path: &[u8]) -> Result<(), FsError> {
        let separator = path.iter().rposition(|byte| *byte == b'/').unwrap();
        let parent = if separator == 0 {
            &path[..1]
        } else {
            &path[..separator]
        };
        if self.is_dir(parent) {
            Ok(())
        } else if self.find_file(parent).is_some() {
            Err(FsError::NotDirectory)
        } else {
            Err(FsError::NotFound)
        }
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
    if path.len() > MAX_PATH {
        return Err(FsError::PathTooLong);
    }
    Ok(())
}

fn validate_directory_path(path: &[u8]) -> Result<(), FsError> {
    if path == b"/" {
        return Ok(());
    }
    validate_path(path)
}

fn child_name<'a>(parent: &[u8], path: &'a [u8]) -> Option<&'a [u8]> {
    let relative = if parent == b"/" {
        path.strip_prefix(b"/")?
    } else {
        path.strip_prefix(parent)?.strip_prefix(b"/")?
    };
    if relative.is_empty() || relative.contains(&b'/') {
        return None;
    }
    Some(relative)
}

fn is_child(parent: &[u8], path: &[u8]) -> bool {
    if parent == b"/" {
        path.starts_with(b"/") && path.len() > 1
    } else {
        path.strip_prefix(parent)
            .is_some_and(|suffix| suffix.starts_with(b"/"))
    }
}

#[cfg(test)]
mod tests {
    use super::{EntryKind, FsError, MAX_DIRECTORIES, MAX_FILES, RamFs};

    #[test]
    fn creates_nested_directories_and_lists_only_direct_children() {
        let mut fs = RamFs::new();
        fs.mkdir(b"/home").unwrap();
        fs.mkdir(b"/home/user").unwrap();
        fs.mkdir(b"/home/user/docs").unwrap();
        fs.write(b"/home/user/notes.txt", b"first").unwrap();
        fs.write(b"/home/user/docs/readme.txt", b"nested").unwrap();

        let entries = fs
            .entries(b"/home/user")
            .unwrap()
            .collect::<std::vec::Vec<_>>();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, b"docs");
        assert_eq!(entries[0].kind, EntryKind::Directory);
        assert_eq!(entries[1].name, b"notes.txt");
        assert_eq!(entries[1].kind, EntryKind::File);
        assert_eq!(fs.entries(b"/home/user/docs").unwrap().count(), 1);
        assert_eq!(fs.read(b"/home/user/docs/readme.txt"), Ok(&b"nested"[..]));
    }

    #[test]
    fn rejects_missing_parents_conflicts_and_nonempty_directory_removal() {
        let mut fs = RamFs::new();
        assert_eq!(fs.mkdir(b"/missing/child"), Err(FsError::NotFound));
        fs.mkdir(b"/home").unwrap();
        fs.write(b"/home/note", b"text").unwrap();
        assert_eq!(fs.mkdir(b"/home/note"), Err(FsError::AlreadyExists));
        assert_eq!(
            fs.write(b"/home/child/note", b"text"),
            Err(FsError::NotFound)
        );
        assert_eq!(fs.rmdir(b"/home"), Err(FsError::DirectoryNotEmpty));
        assert!(matches!(
            fs.entries(b"/home/note"),
            Err(FsError::NotDirectory)
        ));
    }

    #[test]
    fn touch_preserves_existing_data_and_removal_frees_capacity() {
        let mut fs = RamFs::new();
        fs.mkdir(b"/tmp").unwrap();
        fs.write(b"/tmp/data", b"preserve").unwrap();
        fs.touch(b"/tmp/data").unwrap();
        assert_eq!(fs.read(b"/tmp/data"), Ok(&b"preserve"[..]));
        fs.remove_file(b"/tmp/data").unwrap();
        fs.touch(b"/tmp/data").unwrap();
        assert_eq!(fs.read(b"/tmp/data"), Ok(&b""[..]));
        assert_eq!(fs.rmdir(b"/tmp"), Err(FsError::DirectoryNotEmpty));
        fs.remove_file(b"/tmp/data").unwrap();
        fs.rmdir(b"/tmp").unwrap();
    }

    #[test]
    fn enforces_entry_and_path_limits_while_reusing_removed_slots() {
        let mut fs = RamFs::new();
        for index in 0..MAX_FILES {
            let path = std::format!("/file{index}");
            fs.touch(path.as_bytes()).unwrap();
        }
        assert_eq!(fs.touch(b"/overflow"), Err(FsError::NoSpace));
        fs.remove_file(b"/file0").unwrap();
        fs.touch(b"/replacement").unwrap();

        for index in 0..MAX_DIRECTORIES {
            let path = std::format!("/dir{index}");
            fs.mkdir(path.as_bytes()).unwrap();
        }
        assert_eq!(fs.mkdir(b"/overflow"), Err(FsError::NoSpace));
        fs.rmdir(b"/dir0").unwrap();
        fs.mkdir(b"/replacement-dir").unwrap();

        assert_eq!(
            fs.touch(b"/abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijkl"),
            Err(FsError::PathTooLong)
        );
    }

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
