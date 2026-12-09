//! # Filesystem requests
//!
//! Files, directories and paths, one path per request, shared by every
//! filesystem crate (Maildir, vdir, mbox).
//!
//! The requests live in [`file`](mod@file), [`dir`] and [`path`]; this
//! module holds their error and the [`Fs`] group.
//!
//! ## Paths
//!
//! A path is a `String` of `/`-separated components, which the host passes
//! to its filesystem as is (std takes `/` on Windows too). Text, because a
//! coroutine composes names as text, and every host (Unix bytes, Windows
//! UTF-16, a remote store) then gets the same path.
//!
//! The cost: a name that is not UTF-8 cannot be named. [`FsDirRead`] lists
//! it with U+FFFD in place of the invalid bytes, and a request naming that
//! lossy name reaches the file having it, if any, never the entry listed.
//!
//! Two requests reach paths given by the user, such as a configuration
//! file named on the command line, and take any path of the host's
//! platform ([`FsPath`](path::FsPath)): [`FsFileRead`] and [`FsPathMeta`].
//! A text path converts into one as is.
//!
//! ## What is not here
//!
//! Locks are the protocol's own requests, as anything one format alone
//! needs. The clock, randomness and the process's identity are given to the
//! coroutine, or asked through [`time`](crate::time) and
//! [`random`](crate::random).
//!
//! ## Failures
//!
//! Every reply is a `Result` over [`FsError`]. A missing path is
//! [`FsError::NotFound`], never an empty reply, so a coroutine tells a
//! missing directory from an empty one.

pub mod dir;
pub mod file;
pub mod path;

use core::{error::Error, fmt};

use alloc::sync::Arc;

use crate::{
    fs::{
        dir::{FsDirCreate, FsDirRead, FsDirRemove, FsDirSync},
        file::{
            FsFileCopy, FsFileRead, FsFileReadRange, FsFileRemove, FsFileSync, FsFileTruncate,
            FsFileWrite, FsFileWriteRange,
        },
        path::{FsPathCanonicalize, FsPathMeta, FsPathRename},
    },
    vocab,
    vocab::{Request, Yields},
};

/// Why a filesystem request failed.
///
/// A release may add a variant: match it with a wildcard arm.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum FsError {
    /// Nothing is at the path, or a parent is missing (a file where a
    /// directory is expected counts as missing).
    ///
    /// A directory renamed over a file is no missing path: it fails with
    /// [`FsError::Failed`].
    NotFound,
    /// Something is at the path already: a file created new, a directory
    /// over a file.
    AlreadyExists,
    /// The host may not read or change the path.
    PermissionDenied,
    /// The path no longer leads to the file the host holds open at it,
    /// renamed, removed or replaced: nothing was read or written.
    ///
    /// Only a host holding files open across requests, for a lock, answers
    /// it: a write the lock no longer covers stops there.
    Replaced,
    /// The host interrupted the request: the coroutine stops at once.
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
/// A layer or a host fails any request of the group with
/// `answer.reply(V::reply(Q::fail(err)))`.
pub trait FsFallible: Request {
    /// The reply carrying `err`.
    fn fail<'a>(err: FsError) -> Self::Output<'a>;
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
            $crate::fs::file::FsFileRead,
            $crate::fs::file::FsFileWrite,
            $crate::fs::file::FsFileReadRange,
            $crate::fs::file::FsFileWriteRange,
            $crate::fs::file::FsFileTruncate,
            $crate::fs::file::FsFileRemove,
            $crate::fs::file::FsFileCopy,
            $crate::fs::file::FsFileSync,
            $crate::fs::dir::FsDirRead,
            $crate::fs::dir::FsDirCreate,
            $crate::fs::dir::FsDirRemove,
            $crate::fs::dir::FsDirSync,
            $crate::fs::path::FsPathRename,
            $crate::fs::path::FsPathMeta,
            $crate::fs::path::FsPathCanonicalize,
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
