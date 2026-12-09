//! # Path requests
//!
//! Paths to rename, inspect and resolve, whatever they lead to.

use core::time::Duration;

use alloc::string::String;

use crate::{
    driver::Yielding,
    fs::FsError,
    io::{AsIs, Io},
    vocab::{Request, Vocab, Yields},
};

/// What a path is, symbolic links followed.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum FsKind {
    /// A regular file.
    File,
    /// A directory.
    Dir,
    /// Anything else: a socket, a device, a pipe.
    Other,
    /// Nothing: a symbolic link to nothing, or a directory entry gone
    /// between its listing and the reading of its kind.
    Missing,
}

/// What a path's metadata says, symbolic links followed.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct FsMeta {
    /// What the path is, never [`FsKind::Missing`]: a missing path fails
    /// with [`FsError::NotFound`].
    pub kind: FsKind,
    /// The length in bytes.
    pub len: u64,
    /// The last modification since the Unix epoch; `None` where the
    /// platform gives none, or before the epoch.
    pub modified: Option<Duration>,
    /// The inode number, 0 where the platform has none.
    pub inode: u64,
}

/// The two paths of [`FsPathRename`] and
/// [`FsFileCopy`](crate::fs::file::FsFileCopy).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FsPathPair {
    /// The path the request starts from.
    pub from: String,
    /// The path it ends at.
    pub to: String,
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

/// Reads a path's metadata, symbolic links followed: also whether it exists,
/// and as what.
pub enum FsPathMeta {}

impl Request for FsPathMeta {
    type Params = String;
    type Output<'a> = Result<FsMeta, FsError>;
}

/// Resolves a path to its absolute form, every symbolic link, `.` and `..`
/// resolved; replies with it.
///
/// Tells two paths to one directory from two directories, against link
/// cycles.
pub enum FsPathCanonicalize {}

impl Request for FsPathCanonicalize {
    type Params = String;
    type Output<'a> = Result<String, FsError>;
}

/// The path requests asked through [`Io`], each reply as is.
impl<V: Vocab> Io<V> {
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

crate::slot::route!(Fs: FsPathRename, FsPathMeta, FsPathCanonicalize);
