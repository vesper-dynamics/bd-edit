//! Regular UTF-8 files, exact observed identity and explicitly reviewed atomic saves.
use rustix::fs::{Mode, OFlags};
use std::{
    fs,
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, PermissionsExt},
    },
    path::{Path, PathBuf},
};
pub const LIMIT: usize = 512 * 1024;
type Result<T> = io::Result<T>;
fn err(message: &str) -> io::Error {
    io::Error::other(message)
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stamp {
    dev: u64,
    ino: u64,
    len: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
    mode: u32,
    uid: u32,
    gid: u32,
    links: u64,
}
impl Stamp {
    fn of(m: &fs::Metadata) -> Self {
        Self {
            dev: m.dev(),
            ino: m.ino(),
            len: m.len(),
            mtime: (m.mtime(), m.mtime_nsec()),
            ctime: (m.ctime(), m.ctime_nsec()),
            mode: m.mode(),
            uid: m.uid(),
            gid: m.gid(),
            links: m.nlink(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileBase {
    path: PathBuf,
    parent: (u64, u64),
    stamp: Option<Stamp>,
    text: String,
    crlf: bool,
}
fn parent(path: &Path) -> Result<(PathBuf, fs::File, (u64, u64))> {
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()?.join(path)
    };
    let name = absolute
        .file_name()
        .ok_or_else(|| err("Choose a file path"))?;
    let original = absolute
        .parent()
        .ok_or_else(|| err("Missing parent directory"))?;
    let canonical = original.canonicalize()?;
    // Explicitly chosen relative input may be normalized, but never silently follow a symlink.
    if original
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
        || original != canonical
    {
        return Err(err("Choose a canonical directory without links or .."));
    }
    let fd = rustix::fs::open(
        &canonical,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let file = fs::File::from(fd);
    let m = file.metadata()?;
    if !m.is_dir() {
        return Err(err("Parent is not a directory"));
    }
    Ok((canonical.join(name), file, (m.dev(), m.ino())))
}
fn anchor(dir: &fs::File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()))
}
fn valid_text(text: &str) -> Result<()> {
    bd_editor::document::session::Session::try_new(text, LIMIT)
        .map(|_| ())
        .map_err(|_| err("Unsupported or oversized document text"))
}
fn read_at(dir: &fs::File, name: &std::ffi::OsStr) -> Result<(Stamp, String, bool)> {
    let f = fs::File::from(rustix::fs::openat(
        dir,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    let m = f.metadata()?;
    if !m.is_file() || m.len() > LIMIT as u64 {
        return Err(err("Not a bounded regular UTF-8 file"));
    }
    let stamp = Stamp::of(&m);
    let mut text = String::new();
    (&f).take((LIMIT + 1) as u64).read_to_string(&mut text)?;
    if text.len() > LIMIT
        || Stamp::of(&f.metadata()?) != stamp
        || Stamp::of(&fs::symlink_metadata(anchor(dir).join(name))?) != stamp
    {
        return Err(err("File changed during read"));
    }
    let crlf = text.contains("\r\n");
    let body = text.replace("\r\n", "\n");
    if body.contains('\r')
        || (crlf && text.bytes().filter(|b| *b == b'\n').count() != text.matches("\r\n").count())
    {
        return Err(err("Mixed line endings; not opened"));
    }
    valid_text(&body)?;
    Ok((stamp, body, crlf))
}
fn absent(dir: &fs::File, name: &std::ffi::OsStr) -> Result<()> {
    match fs::symlink_metadata(anchor(dir).join(name)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(_) => Err(err("File already exists")),
    }
}
fn no_xattrs(result: rustix::io::Result<usize>) -> Result<()> {
    match result {
        Ok(0) | Err(rustix::io::Errno::OPNOTSUPP) => Ok(()),
        Ok(_) => Err(err("Extended attributes or ACLs; save refused")),
        Err(e) => Err(e.into()),
    }
}
impl FileBase {
    /// Existing regular file or explicitly chosen new, uncreated file.
    pub fn open(path: &Path, new: bool) -> Result<Self> {
        let (path, dir, identity) = parent(path)?;
        let name = path.file_name().ok_or_else(|| err("Invalid filename"))?;
        let (stamp, text, crlf) = if new {
            absent(&dir, name)?;
            (None, String::new(), false)
        } else {
            let (s, t, c) = read_at(&dir, name)?;
            (Some(s), t, c)
        };
        Ok(Self {
            path,
            parent: identity,
            stamp,
            text,
            crlf,
        })
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn is_new(&self) -> bool {
        self.stamp.is_none()
    }
    fn verify(&self, dir: &fs::File, name: &std::ffi::OsStr) -> Result<()> {
        if let Some(stamp) = &self.stamp {
            if stamp.uid != rustix::process::geteuid().as_raw()
                || stamp.gid != rustix::process::getegid().as_raw()
                || stamp.links != 1
                || stamp.mode & 0o7000 != 0
            {
                return Err(err("Linked or specially owned file; save refused"));
            }
            if read_at(dir, name)? != (stamp.clone(), self.text.clone(), self.crlf) {
                return Err(err(
                    "File changed on disk; nothing saved. Reopen or Save copy.",
                ));
            }
            no_xattrs(rustix::fs::llistxattr_query(anchor(dir).join(name)))?;
        } else {
            absent(dir, name)?
        }
        Ok(())
    }
    /// Create a new target preserving this buffer's observed line-ending style.
    pub fn copy_target(&self, path: &Path) -> Result<Self> {
        let mut target = Self::open(path, true)?;
        target.crlf = self.crlf;
        Ok(target)
    }
    /// Explicit Save only. Preserve pure LF/CRLF and permission bits; do not follow links.
    pub fn save(&self, text: &str) -> Result<Self> {
        valid_text(text)?;
        let (path, dir, identity) = parent(&self.path)?;
        if identity != self.parent || path != self.path {
            return Err(err("Parent directory changed; save refused"));
        }
        let name = path.file_name().ok_or_else(|| err("Invalid filename"))?;
        self.verify(&dir, name)?;
        let mut temp = tempfile::NamedTempFile::new_in(anchor(&dir))?;
        if let Some(stamp) = &self.stamp {
            temp.as_file()
                .set_permissions(fs::Permissions::from_mode(stamp.mode & 0o777))?;
            if temp.as_file().metadata()?.gid() != stamp.gid {
                return Err(err("Replacement ownership would change"));
            }
            no_xattrs(rustix::fs::flistxattr_query(temp.as_file()))?;
        }
        let bytes = if self.crlf {
            text.replace('\n', "\r\n")
        } else {
            text.to_owned()
        };
        if bytes.len() > LIMIT {
            return Err(err("Encoded file exceeds limit"));
        }
        temp.write_all(bytes.as_bytes())?;
        temp.as_file().sync_all()?;
        let (_, _, current) = parent(&path)?;
        if current != identity {
            return Err(err("Parent changed during save"));
        }
        self.verify(&dir, name)?;
        let dest = anchor(&dir).join(name);
        let saved = if self.is_new() {
            temp.persist_noclobber(&dest)
        } else {
            temp.persist(&dest)
        }
        .map_err(|e| e.error)?;
        let meta = saved.metadata()?;
        let _ = dir.sync_all();
        Ok(Self {
            path,
            parent: identity,
            stamp: Some(Stamp::of(&meta)),
            text: text.to_owned(),
            crlf: self.crlf,
        })
    }
}
