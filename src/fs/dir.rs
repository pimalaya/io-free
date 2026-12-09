//! # Directory requests
//!
//! Directories to list, create with their parents, remove and flush.

use alloc::{string::String, vec::Vec};

use crate::{
    driver::Yielding,
    fs::{FsError, path::FsKind},
    io::{AsIs, Io},
    vocab::{Request, Vocab, Yields},
};

/// One entry of a directory.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct FsDirEntry {
    /// The entry's name, without its directory: its path is the directory's,
    /// `/` and this name.
    pub name: String,
    /// What the entry is, a symbolic link followed.
    pub kind: FsKind,
    /// Whether the entry itself is a symbolic link; unset for an entry gone
    /// before its kind was read.
    pub link: bool,
}

/// What [`FsDirRemove`] asks.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FsDirRemoveParams {
    /// The directory to remove.
    pub path: String,
    /// Whether everything inside goes with it; otherwise it must be empty.
    pub recursive: bool,
}

/// Lists a directory; replies with its entries, in no particular order,
/// without `.` and `..`.
pub enum FsDirRead {}

impl Request for FsDirRead {
    type Params = String;
    type Output<'a> = Result<Vec<FsDirEntry>, FsError>;
}

/// Creates a directory and its missing parents; one already there is no
/// failure, a file there is [`FsError::AlreadyExists`].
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

/// Flushes a directory to stable storage, so the names it holds survive a
/// power cut.
///
/// A host on a platform unable to flush a directory answers it done.
pub enum FsDirSync {}

impl Request for FsDirSync {
    type Params = String;
    type Output<'a> = Result<(), FsError>;
}

/// The directory requests asked through [`Io`], each reply as is.
impl<V: Vocab> Io<V> {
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
}

crate::slot::route!(Fs: FsDirRead, FsDirCreate, FsDirRemove, FsDirSync);
