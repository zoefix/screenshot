//! Makes something else of a movie: a part of it, faster, smaller, with something around it, or in another format.

use std::io::{self, BufRead, Write};

/// Answers every `ToExport` that comes in until there are no more.
pub fn serve(_input: &mut (impl BufRead + Send), _output: &mut (impl Write + Send)) -> io::Result<()> {
    Ok(())
}
