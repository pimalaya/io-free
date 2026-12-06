//! # Filesystem requests
//!
//! Files and directories to read, write, rename and remove, one path per
//! request, shared by every filesystem crate (Maildir, vdir, mbox).
//!
//! ## Paths
//!
//! A path is a `String` whose components are separated by `/`, absolute or
//! relative to the host's working directory, which the host passes to its
//! filesystem as is (std accepts `/` on Windows too). It is text rather than
//! bytes because a coroutine composes names as text (a Maildir unique name, a
//! vdir item, an mbox beside its temporary file), and because the same path
//! then reaches any host: Unix names are bytes, Windows ones UTF-16, and a
//! remote or in-memory filesystem has its own. The cost is that a file whose
//! name is not valid UTF-8 cannot be named: [`FsDirRead`] gives such an
//! entry with the invalid sequences replaced by U+FFFD, and a request naming
//! that lossy name reaches the file which has it, if any (two entries may
//! even share it), never the entry listed: [`FsError::NotFound`] when no
//! file has it.
//!
//! ## What is not here
//!
//! Locks (a dotlock, an fcntl lock) are the protocol's own requests, as is
//! anything only one format needs. The clock, randomness and the identity of
//! the process (pid, host name) are parameters a coroutine is given before it
//! runs, or the [`time`](crate::time) and [`random`](crate::random)
//! requests: no filesystem request asks them.
//!
//! ## Failures
//!
//! Every reply is a `Result` over [`FsError`]. A missing path is
//! [`FsError::NotFound`], never an empty reply, so a coroutine tells a
//! missing directory from an empty one and decides itself what a missing
//! path means (nothing to list, nothing to remove).
//!
//! A host keeping a file open across requests, for a lock taken on it,
//! answers [`FsError::Replaced`] once the path it was held at leads
//! elsewhere or nowhere: a coroutine tells it without the host's own error
//! type.

use core::{error::Error, fmt, time::Duration};

use alloc::{string::String, sync::Arc, vec::Vec};

use crate::{
    driver::Yielding,
    io::{AsIs, Io},
    vocab,
    vocab::{Request, Vocab, Yields},
};

/// Why a filesystem request failed.
///
/// A release may add a variant: match it with a wildcard arm.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum FsError {
    /// Nothing is at the path, or one of its parents is missing: a file
    /// standing where a directory is expected counts as missing. A
    /// directory renamed over a file is no missing path: it fails with
    /// [`FsError::Failed`].
    NotFound,
    /// Something is at the path already: a file created new, a directory
    /// over a file.
    AlreadyExists,
    /// The host may not read or change the path.
    PermissionDenied,
    /// The path no longer leads to the file the host holds open at it:
    /// another program renamed, removed or replaced it. The request read
    /// and wrote nothing.
    ///
    /// Only a host keeping files open across requests, for a lock taken on
    /// them, answers it: a write the lock no longer covers stops there.
    Replaced,
    /// The host interrupted the request (a cancellation, a shutdown): the
    /// coroutine stops at once.
    Interrupted,
    /// The host's own error, whole: it is this error's source.
    Failed(Arc<dyn Error + Send + Sync>),
}

impl FsError {
    /// Wraps the host's own error, keeping its source chain.
    pub fn failed(err: impl Error + Send + Sync + 'static) -> Self {
        Self::Failed(Arc::new(err))
    }
}

impl fmt::Display for FsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("Path not found"),
            Self::AlreadyExists => f.write_str("Path already exists"),
            Self::PermissionDenied => f.write_str("Permission denied on path"),
            Self::Replaced => f.write_str("Path no longer leads to the file held at it"),
            Self::Interrupted => f.write_str("Filesystem request interrupted by the host"),
            Self::Failed(_) => f.write_str("Filesystem request failed"),
        }
    }
}

impl Error for FsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Failed(err) => Some(&**err),
            _ => None,
        }
    }
}

/// A filesystem request, whose reply may be an [`FsError`].
///
/// For a layer or a host failing any request of the group generically:
/// `answer.reply(V::reply(Q::fail(err)))`.
pub trait FsFallible: Request {
    /// The reply carrying `err`.
    fn fail<'a>(err: FsError) -> Self::Output<'a>;
}

/// What a path is, symbolic links followed.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum FsKind {
    /// A regular file.
    File,
    /// A directory.
    Dir,
    /// Anything else: a socket, a device, a pipe.
    Other,
    /// Nothing: a symbolic link to nothing, or a directory entry renamed or
    /// removed between its listing and the reading of its kind.
    Missing,
}

/// One entry of a directory.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct FsDirEntry {
    /// The entry's name, without its directory: the path of the entry is
    /// the directory's, `/` and this name.
    pub name: String,
    /// What the entry is, a symbolic link followed.
    pub kind: FsKind,
    /// Whether the entry itself is a symbolic link; unset for an entry gone
    /// before its kind was read.
    pub link: bool,
}

/// What a path's metadata says, symbolic links followed.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct FsMeta {
    /// What the path is, never [`FsKind::Missing`]: a missing path fails
    /// with [`FsError::NotFound`].
    pub kind: FsKind,
    /// The length in bytes.
    pub len: u64,
    /// The last modification, as the time since the Unix epoch; `None`
    /// where the platform gives none, or before the epoch.
    pub modified: Option<Duration>,
    /// The inode number, 0 where the platform has none.
    pub inode: u64,
}

/// How [`FsFileWrite`] treats a file already there.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum FsFileWriteMode {
    /// Creates the file, or empties the one there first.
    #[default]
    Create,
    /// Creates the file, failing with [`FsError::AlreadyExists`] when one is
    /// there: the check and the creation are one step, as `O_EXCL`.
    CreateNew,
    /// Empties the file there first, failing with [`FsError::NotFound`]
    /// when there is none.
    Truncate,
}

/// What [`FsFileWrite`] asks.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FsFileWriteParams {
    /// The file to write.
    pub path: String,
    /// Its whole content.
    pub bytes: Vec<u8>,
    /// How a file already there is treated.
    pub mode: FsFileWriteMode,
    /// Whether a file this request creates is readable and writable by its
    /// owner alone (mode 0600 on Unix), where the platform has such
    /// permissions; otherwise it takes the host's defaults. A file already
    /// there keeps its permissions.
    pub private: bool,
}

/// What [`FsFileReadRange`] asks.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FsFileReadRangeParams {
    /// The file to read.
    pub path: String,
    /// Where the range starts, in bytes from the start of the file.
    pub offset: u64,
    /// The most bytes to read.
    pub len: usize,
}

/// What [`FsFileWriteRange`] asks.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FsFileWriteRangeParams {
    /// The file to write, which must exist.
    pub path: String,
    /// Where the bytes go, in bytes from the start of the file.
    pub offset: u64,
    /// The bytes to write.
    pub bytes: Vec<u8>,
}

/// What [`FsFileTruncate`] asks.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FsFileTruncateParams {
    /// The file to cut or extend, which must exist.
    pub path: String,
    /// Its new length in bytes.
    pub len: u64,
}

/// What [`FsDirRemove`] asks.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FsDirRemoveParams {
    /// The directory to remove.
    pub path: String,
    /// Whether everything inside goes with it; otherwise it must be empty.
    pub recursive: bool,
}

/// The two paths of [`FsPathRename`] and [`FsFileCopy`].
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FsPathPair {
    /// The path the request starts from.
    pub from: String,
    /// The path it ends at.
    pub to: String,
}

/// Reads a whole file; replies with its bytes.
pub enum FsFileRead {}

impl Request for FsFileRead {
    type Params = String;
    type Output<'a> = Result<Vec<u8>, FsError>;
}

/// Writes a whole file, as its [`FsFileWriteMode`] says.
///
/// The parent directory must exist. A write failing midway may leave part of
/// the bytes: a coroutine wanting a file whole or not at all writes another
/// path, then renames it over ([`FsPathRename`]).
pub enum FsFileWrite {}

impl Request for FsFileWrite {
    type Params = FsFileWriteParams;
    type Output<'a> = Result<(), FsError>;
}

/// Reads at most `len` bytes of a file from `offset`; replies with them.
///
/// Fewer bytes than asked mean the end of the file, none an offset at or
/// past it.
pub enum FsFileReadRange {}

impl Request for FsFileReadRange {
    type Params = FsFileReadRangeParams;
    type Output<'a> = Result<Vec<u8>, FsError>;
}

/// Writes bytes into an existing file at `offset`, extending it when they go
/// past its end.
///
/// A write starting at or past the end and failing leaves the file at its
/// former length, so a failed append leaves no partial bytes.
pub enum FsFileWriteRange {}

impl Request for FsFileWriteRange {
    type Params = FsFileWriteRangeParams;
    type Output<'a> = Result<(), FsError>;
}

/// Cuts an existing file to a length, or extends it with zeros.
pub enum FsFileTruncate {}

impl Request for FsFileTruncate {
    type Params = FsFileTruncateParams;
    type Output<'a> = Result<(), FsError>;
}

/// Removes a file, or a symbolic link itself.
pub enum FsFileRemove {}

impl Request for FsFileRemove {
    type Params = String;
    type Output<'a> = Result<(), FsError>;
}

/// Copies a file's bytes to another path, replacing a file there; replies
/// with how many bytes were copied.
///
/// A copy onto the file itself (both paths leading to one file, however
/// spelled) is refused with [`FsError::Failed`], the file left whole:
/// emptying the target first would empty the source.
pub enum FsFileCopy {}

impl Request for FsFileCopy {
    type Params = FsPathPair;
    type Output<'a> = Result<u64, FsError>;
}

/// Flushes a file's bytes and metadata to stable storage.
///
/// A host on a platform unable to flush a file it may not write answers it
/// done.
pub enum FsFileSync {}

impl Request for FsFileSync {
    type Params = String;
    type Output<'a> = Result<(), FsError>;
}

/// Lists a directory; replies with its entries, in no particular order,
/// without `.` and `..`.
pub enum FsDirRead {}

impl Request for FsDirRead {
    type Params = String;
    type Output<'a> = Result<Vec<FsDirEntry>, FsError>;
}

/// Creates a directory and its missing parents; a directory already there is
/// no failure, a file there is [`FsError::AlreadyExists`].
pub enum FsDirCreate {}

impl Request for FsDirCreate {
    type Params = String;
    type Output<'a> = Result<(), FsError>;
}

/// Removes a directory, empty or with everything inside.
pub enum FsDirRemove {}

impl Request for FsDirRemove {
    type Params = FsDirRemoveParams;
    type Output<'a> = Result<(), FsError>;
}

/// Flushes a directory to stable storage, so that the names it holds
/// survive a power cut.
///
/// A host on a platform unable to flush a directory answers it done.
pub enum FsDirSync {}

impl Request for FsDirSync {
    type Params = String;
    type Output<'a> = Result<(), FsError>;
}

/// Renames a file or a directory, replacing a file at the new path in one
/// step where the platform does (POSIX `rename`).
///
/// Both paths are on one filesystem: across two, the host fails it.
pub enum FsPathRename {}

impl Request for FsPathRename {
    type Params = FsPathPair;
    type Output<'a> = Result<(), FsError>;
}

/// Reads a path's metadata, symbolic links followed.
///
/// Also what tells whether a path exists, and as what.
pub enum FsPathMeta {}

impl Request for FsPathMeta {
    type Params = String;
    type Output<'a> = Result<FsMeta, FsError>;
}

/// Resolves a path to its absolute form, every symbolic link, `.` and `..`
/// resolved; replies with it.
///
/// Tells two paths to one directory apart from two directories, against
/// symbolic link cycles.
pub enum FsPathCanonicalize {}

impl Request for FsPathCanonicalize {
    type Params = String;
    type Output<'a> = Result<String, FsError>;
}

/// Every filesystem request: what a host with a filesystem answers.
pub trait FsIo:
    Yields<FsFileRead>
    + Yields<FsFileWrite>
    + Yields<FsFileReadRange>
    + Yields<FsFileWriteRange>
    + Yields<FsFileTruncate>
    + Yields<FsFileRemove>
    + Yields<FsFileCopy>
    + Yields<FsFileSync>
    + Yields<FsDirRead>
    + Yields<FsDirCreate>
    + Yields<FsDirRemove>
    + Yields<FsDirSync>
    + Yields<FsPathRename>
    + Yields<FsPathMeta>
    + Yields<FsPathCanonicalize>
{
}

impl<V> FsIo for V where
    V: Yields<FsFileRead>
        + Yields<FsFileWrite>
        + Yields<FsFileReadRange>
        + Yields<FsFileWriteRange>
        + Yields<FsFileTruncate>
        + Yields<FsFileRemove>
        + Yields<FsFileCopy>
        + Yields<FsFileSync>
        + Yields<FsDirRead>
        + Yields<FsDirCreate>
        + Yields<FsDirRemove>
        + Yields<FsDirSync>
        + Yields<FsPathRename>
        + Yields<FsPathMeta>
        + Yields<FsPathCanonicalize>
{
}

vocab! {
    Fs, FsYield, FsOutput {
        FileRead(FsFileRead),
        FileWrite(FsFileWrite),
        FileReadRange(FsFileReadRange),
        FileWriteRange(FsFileWriteRange),
        FileTruncate(FsFileTruncate),
        FileRemove(FsFileRemove),
        FileCopy(FsFileCopy),
        FileSync(FsFileSync),
        DirRead(FsDirRead),
        DirCreate(FsDirCreate),
        DirRemove(FsDirRemove),
        DirSync(FsDirSync),
        PathRename(FsPathRename),
        PathMeta(FsPathMeta),
        PathCanonicalize(FsPathCanonicalize),
    }
}

/// The [`Fs`] group of requests, for a vocabulary entry.
///
/// Embedded by an entry written `Fs(group io_free::fs_group)`.
#[macro_export]
macro_rules! fs_group {
    (@yield) => { $crate::fs::FsYield };
    (@output $a:lifetime) => { $crate::fs::FsOutput<$a> };
    (@embed $($args:tt)*) => {
        $crate::vocab!(@embed $crate::fs::Fs, [
            $crate::fs::FsFileRead,
            $crate::fs::FsFileWrite,
            $crate::fs::FsFileReadRange,
            $crate::fs::FsFileWriteRange,
            $crate::fs::FsFileTruncate,
            $crate::fs::FsFileRemove,
            $crate::fs::FsFileCopy,
            $crate::fs::FsFileSync,
            $crate::fs::FsDirRead,
            $crate::fs::FsDirCreate,
            $crate::fs::FsDirRemove,
            $crate::fs::FsDirSync,
            $crate::fs::FsPathRename,
            $crate::fs::FsPathMeta,
            $crate::fs::FsPathCanonicalize,
        ], $($args)*);
    };
}

macro_rules! fs_fallible {
    ($($q:ty),* $(,)?) => {
        $(
            impl FsFallible for $q {
                fn fail<'a>(err: FsError) -> Self::Output<'a> {
                    Err(err)
                }
            }
        )*
    };
}

fs_fallible!(
    FsFileRead,
    FsFileWrite,
    FsFileReadRange,
    FsFileWriteRange,
    FsFileTruncate,
    FsFileRemove,
    FsFileCopy,
    FsFileSync,
    FsDirRead,
    FsDirCreate,
    FsDirRemove,
    FsDirSync,
    FsPathRename,
    FsPathMeta,
    FsPathCanonicalize,
);

/// The filesystem requests asked through [`Io`], one method per request,
/// each the request asked through [`Io::r#yield`](Io#method.yield) with its
/// reply as is.
impl<V: Vocab> Io<V> {
    /// Reads the whole file at `path`.
    pub fn file_read(
        self,
        path: impl Into<String>,
    ) -> Yielding<V, FsFileRead, AsIs<Result<Vec<u8>, FsError>>>
    where
        V: Yields<FsFileRead>,
    {
        Yielding::new(path.into(), |reply| reply)
    }

    /// Writes a whole file, as `params` say.
    pub fn file_write(
        self,
        params: FsFileWriteParams,
    ) -> Yielding<V, FsFileWrite, AsIs<Result<(), FsError>>>
    where
        V: Yields<FsFileWrite>,
    {
        Yielding::new(params, |reply| reply)
    }

    /// Reads at most `len` bytes of the file at `path` from `offset`.
    pub fn file_read_range(
        self,
        path: impl Into<String>,
        offset: u64,
        len: usize,
    ) -> Yielding<V, FsFileReadRange, AsIs<Result<Vec<u8>, FsError>>>
    where
        V: Yields<FsFileReadRange>,
    {
        let path = path.into();
        Yielding::new(FsFileReadRangeParams { path, offset, len }, |reply| reply)
    }

    /// Writes `bytes` into the existing file at `path` from `offset`.
    pub fn file_write_range(
        self,
        path: impl Into<String>,
        offset: u64,
        bytes: Vec<u8>,
    ) -> Yielding<V, FsFileWriteRange, AsIs<Result<(), FsError>>>
    where
        V: Yields<FsFileWriteRange>,
    {
        let path = path.into();
        let params = FsFileWriteRangeParams {
            path,
            offset,
            bytes,
        };
        Yielding::new(params, |reply| reply)
    }

    /// Cuts or extends the existing file at `path` to `len` bytes.
    pub fn file_truncate(
        self,
        path: impl Into<String>,
        len: u64,
    ) -> Yielding<V, FsFileTruncate, AsIs<Result<(), FsError>>>
    where
        V: Yields<FsFileTruncate>,
    {
        let path = path.into();
        Yielding::new(FsFileTruncateParams { path, len }, |reply| reply)
    }

    /// Removes the file at `path`.
    pub fn file_remove(
        self,
        path: impl Into<String>,
    ) -> Yielding<V, FsFileRemove, AsIs<Result<(), FsError>>>
    where
        V: Yields<FsFileRemove>,
    {
        Yielding::new(path.into(), |reply| reply)
    }

    /// Copies the file at `from` to `to`.
    pub fn file_copy(
        self,
        from: impl Into<String>,
        to: impl Into<String>,
    ) -> Yielding<V, FsFileCopy, AsIs<Result<u64, FsError>>>
    where
        V: Yields<FsFileCopy>,
    {
        let (from, to) = (from.into(), to.into());
        Yielding::new(FsPathPair { from, to }, |reply| reply)
    }

    /// Flushes the file at `path` to stable storage.
    pub fn file_sync(
        self,
        path: impl Into<String>,
    ) -> Yielding<V, FsFileSync, AsIs<Result<(), FsError>>>
    where
        V: Yields<FsFileSync>,
    {
        Yielding::new(path.into(), |reply| reply)
    }

    /// Lists the directory at `path`.
    pub fn dir_read(
        self,
        path: impl Into<String>,
    ) -> Yielding<V, FsDirRead, AsIs<Result<Vec<FsDirEntry>, FsError>>>
    where
        V: Yields<FsDirRead>,
    {
        Yielding::new(path.into(), |reply| reply)
    }

    /// Creates the directory at `path` and its missing parents.
    pub fn dir_create(
        self,
        path: impl Into<String>,
    ) -> Yielding<V, FsDirCreate, AsIs<Result<(), FsError>>>
    where
        V: Yields<FsDirCreate>,
    {
        Yielding::new(path.into(), |reply| reply)
    }

    /// Removes the directory at `path`, with everything inside when
    /// `recursive`.
    pub fn dir_remove(
        self,
        path: impl Into<String>,
        recursive: bool,
    ) -> Yielding<V, FsDirRemove, AsIs<Result<(), FsError>>>
    where
        V: Yields<FsDirRemove>,
    {
        let path = path.into();
        Yielding::new(FsDirRemoveParams { path, recursive }, |reply| reply)
    }

    /// Flushes the directory at `path` to stable storage.
    pub fn dir_sync(
        self,
        path: impl Into<String>,
    ) -> Yielding<V, FsDirSync, AsIs<Result<(), FsError>>>
    where
        V: Yields<FsDirSync>,
    {
        Yielding::new(path.into(), |reply| reply)
    }

    /// Renames `from` to `to`.
    pub fn path_rename(
        self,
        from: impl Into<String>,
        to: impl Into<String>,
    ) -> Yielding<V, FsPathRename, AsIs<Result<(), FsError>>>
    where
        V: Yields<FsPathRename>,
    {
        let (from, to) = (from.into(), to.into());
        Yielding::new(FsPathPair { from, to }, |reply| reply)
    }

    /// Reads the metadata of `path`.
    pub fn path_meta(
        self,
        path: impl Into<String>,
    ) -> Yielding<V, FsPathMeta, AsIs<Result<FsMeta, FsError>>>
    where
        V: Yields<FsPathMeta>,
    {
        Yielding::new(path.into(), |reply| reply)
    }

    /// Resolves `path` to its absolute form.
    pub fn path_canonicalize(
        self,
        path: impl Into<String>,
    ) -> Yielding<V, FsPathCanonicalize, AsIs<Result<String, FsError>>>
    where
        V: Yields<FsPathCanonicalize>,
    {
        Yielding::new(path.into(), |reply| reply)
    }
}
