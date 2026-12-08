//! Reading an adapter's pipe one line at a time, holding at most a fixed
//! number of bytes of any one line.
//!
//! `tokio_util`'s `LinesCodec::new_with_max_length` does the bounding: a line
//! longer than the limit is reported once and then discarded up to its end,
//! after which lines decode normally. `FramedRead` is not used to drive it,
//! because that stream ends at the first decode error - which would turn one
//! over-long line into the end of the session.

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio_util::bytes::BytesMut;
use tokio_util::codec::{Decoder, LinesCodec, LinesCodecError};

/// Lines read from `pipe`, each at most `max_line` bytes.
pub(super) struct BoundedLines<R> {
    pipe:   R,
    codec:  LinesCodec,
    buffer: BytesMut,
    /// The pipe reached its end; what is left in the buffer is the last line.
    eof:    bool,
    /// Everything has been read and handed out.
    done:   bool,
}

impl<R: AsyncRead + Unpin> BoundedLines<R> {
    pub(super) fn new(pipe: R, max_line: usize) -> Self {
        Self { pipe,
               codec: LinesCodec::new_with_max_length(max_line),
               buffer: BytesMut::new(),
               eof: false,
               done: false }
    }

    /// The next line; [`LinesCodecError::MaxLineLengthExceeded`] for one over
    /// the limit, after which the next call reads on; `None` at the end.
    pub(super) async fn next(&mut self) -> Option<Result<String, LinesCodecError>> {
        loop {
            if self.done {
                return None;
            }
            if self.eof {
                // The last, unterminated line - once.
                self.done = true;
                return self.codec.decode_eof(&mut self.buffer).transpose();
            }
            match self.codec.decode(&mut self.buffer) {
                Ok(Some(line)) => return Some(Ok(line)),
                Ok(None) => {}
                Err(error) => return Some(Err(error)),
            }
            match self.pipe.read_buf(&mut self.buffer).await {
                Ok(0) => self.eof = true,
                Ok(_) => {}
                Err(error) => {
                    self.done = true;
                    return Some(Err(error.into()));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio_util::codec::LinesCodecError;

    use super::BoundedLines;

    async fn read_all(input: &'static [u8], max: usize) -> Vec<Result<String, String>> {
        let mut lines = BoundedLines::new(input, max);
        let mut out = Vec::new();
        while let Some(next) = lines.next().await {
            out.push(next.map_err(|error| match error {
                             LinesCodecError::MaxLineLengthExceeded => "too long".to_owned(),
                             LinesCodecError::Io(error) => error.to_string(),
                         }));
        }
        out
    }

    /// An over-long line is reported once and the lines after it still read.
    #[tokio::test]
    async fn reading_goes_on_after_an_over_long_line() {
        let lines = read_all(b"first\nxxxxxxxxxxxxxxxxxxxxxxxx\nsecond\nlast", 8).await;

        assert_eq!(lines,
                   [Ok("first".to_owned()),
                    Err("too long".to_owned()),
                    Ok("second".to_owned()),
                    Ok("last".to_owned())]);
    }

    #[tokio::test]
    async fn an_empty_pipe_has_no_lines() {
        assert_eq!(read_all(b"", 8).await, []);
    }
}
