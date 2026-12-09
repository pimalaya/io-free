//! # Process requests
//!
//! Programs to run, to their end.

use alloc::{string::String, vec::Vec};

use crate::{
    driver::Yielding,
    io::{AsIs, Io},
    vocab::{Request, Vocab, Yields},
};

/// A program to run.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProcessCommand {
    /// The program then its arguments.
    pub argv: Vec<String>,
    /// What the program reads on its standard input.
    pub stdin: Vec<u8>,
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
    type Params = ProcessCommand;
    type Output<'a> = ProcessOutput;
}

/// The process request asked through [`Io`].
impl<V: Vocab> Io<V> {
    /// Runs a program to its end.
    pub fn exec(self, command: ProcessCommand) -> Yielding<V, ProcessExec, AsIs<ProcessOutput>>
    where
        V: Yields<ProcessExec>,
    {
        Yielding::new(command, |output| output)
    }
}

crate::slot::route!(Process: ProcessExec);
