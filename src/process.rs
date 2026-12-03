//! # Process requests
//!
//! Programs to run, to their end.

use alloc::{string::String, vec::Vec};

use crate::vocab::Request;

/// A program to run.
#[derive(Clone, Copy, Debug)]
pub struct ProcessCommand<'a> {
    /// The program then its arguments.
    pub argv: &'a [String],
    /// What the program reads on its standard input, piece by piece.
    pub stdin: &'a [&'a [u8]],
}

/// How a program ended.
#[derive(Clone, Debug, Default)]
pub struct ProcessOutput {
    /// The exit code, `None` when a signal ended it or it could not start.
    pub status: Option<i32>,
    /// What the program wrote on its standard output.
    pub stdout: Vec<u8>,
    /// What it wrote on its standard error, or why it could not start.
    pub stderr: Vec<u8>,
}

/// Runs a program to its end.
pub enum ProcessExec {}

impl Request for ProcessExec {
    type Ask<'a> = ProcessCommand<'a>;
    type Reply<'a> = ProcessOutput;
}
