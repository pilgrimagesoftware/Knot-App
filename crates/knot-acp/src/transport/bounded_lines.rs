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

/// One read from [`BoundedLines`].
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Line {
    Text(String),
    /// Longer than the limit: skipped to its end.
    TooLong,
    /// Not UTF-8: skipped. The codec consumes such a line before saying so,
    /// so the next one reads normally.
    NotUtf8,
}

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

    /// The next line, or a line that was skipped and why - after which the
    /// next call reads on; `None` at the end; an error only when reading the
    /// pipe itself fails, which ends it.
    pub(super) async fn next(&mut self) -> Option<std::io::Result<Line>> {
        loop {
            if self.done {
                return None;
            }
            if self.eof {
                // The last, unterminated line - once.
                self.done = true;
                return classify(self.codec.decode_eof(&mut self.buffer)).map(Ok);
            }
            if let Some(line) = classify(self.codec.decode(&mut self.buffer)) {
                return Some(Ok(line));
            }
            match self.pipe.read_buf(&mut self.buffer).await {
                Ok(0) => self.eof = true,
                Ok(_) => {}
                Err(error) => {
                    self.done = true;
                    return Some(Err(error));
                }
            }
        }
    }
}

/// A decode outcome as a [`Line`]: `None` when no whole line is buffered
/// yet. Every decode error is about one line - too long, or not UTF-8 - and
/// the codec has already moved past it.
fn classify(decoded: Result<Option<String>, LinesCodecError>) -> Option<Line> {
    match decoded {
        Ok(Some(line)) => Some(Line::Text(line)),
        Ok(None) => None,
        Err(LinesCodecError::MaxLineLengthExceeded) => Some(Line::TooLong),
        Err(LinesCodecError::Io(_)) => Some(Line::NotUtf8),
    }
}

#[cfg(test)]
mod tests {
    use super::{BoundedLines, Line};

    async fn read_all(input: &'static [u8], max: usize) -> Vec<Line> {
        let mut lines = BoundedLines::new(input, max);
        let mut out = Vec::new();
        while let Some(next) = lines.next().await {
            out.push(next.expect("reading a slice does not fail"));
        }
        out
    }

    /// An over-long line is reported once and the lines after it still read.
    #[tokio::test]
    async fn reading_goes_on_after_an_over_long_line() {
        let lines = read_all(b"first\nxxxxxxxxxxxxxxxxxxxxxxxx\nsecond\nlast", 8).await;

        assert_eq!(lines,
                   [Line::Text("first".to_owned()),
                    Line::TooLong,
                    Line::Text("second".to_owned()),
                    Line::Text("last".to_owned())]);
    }

    /// #574 review: a line that is not UTF-8 is reported once and skipped,
    /// and the lines after it still read.
    #[tokio::test]
    async fn reading_goes_on_after_a_line_that_is_not_utf8() {
        let lines = read_all(b"first\n\xff\xfe bad\nsecond\n", 64).await;

        assert_eq!(lines,
                   [Line::Text("first".to_owned()),
                    Line::NotUtf8,
                    Line::Text("second".to_owned())]);
    }

    #[tokio::test]
    async fn an_empty_pipe_has_no_lines() {
        assert_eq!(read_all(b"", 8).await, []);
    }
}
