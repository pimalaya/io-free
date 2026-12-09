//! # File requests
//!
//! Files to read and write, whole or at a range, truncate, remove, copy and
//! flush.

use alloc::{string::String, vec::Vec};

use crate::{
    driver::Yielding,
    fs::{
        FsError,
        path::{FsPath, FsPathPair},
    },
    io::{AsIs, Io},
    vocab::{Request, Vocab, Yields},
};

/// How [`FsFileWrite`] treats a file already there.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum FsFileWriteMode {
    /// Creates the file, or empties the one there first.
    #[default]
    Create,
    /// Creates the file, failing with [`FsError::AlreadyExists`] when one is
    /// there, the check and the creation one step (`O_EXCL`).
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
    /// Whether a file this request creates is for its owner alone (mode
    /// 0600 on Unix), where the platform has such permissions.
    ///
    /// A file already there keeps its permissions.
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

/// Reads a whole file; replies with its bytes.
pub enum FsFileRead {}

impl Request for FsFileRead {
    type Params = FsPath;
    type Output<'a> = Result<Vec<u8>, FsError>;
}

/// Writes a whole file, as its [`FsFileWriteMode`] says, its parent
/// directory existing.
///
/// A write failing midway may leave part of the bytes: a file wanted whole
/// or not at all is written at another path, then renamed over.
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

/// Writes bytes into an existing file at `offset`, extending it past its
/// end.
///
/// A write from the end or past it that fails leaves the file at its former
/// length, so a failed append leaves no partial bytes.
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
/// A copy onto the file itself, however spelled, fails with
/// [`FsError::Failed`], the file whole: emptying the target would empty it.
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

/// The file requests asked through [`Io`], each reply as is.
impl<V: Vocab> Io<V> {
    /// Reads the whole file at `path`.
    pub fn file_read(
        self,
        path: impl Into<FsPath>,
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
}

crate::slot::route!(
    Fs: FsFileRead,
    FsFileWrite,
    FsFileReadRange,
    FsFileWriteRange,
    FsFileTruncate,
    FsFileRemove,
    FsFileCopy,
    FsFileSync,
);
