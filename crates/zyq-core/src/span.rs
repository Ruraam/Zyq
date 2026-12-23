//! Source positions and spans.
//!
//! Convention (normative, specification §9): lines and columns are 1-based,
//! columns count Unicode code points, spans are UTF-8 byte offsets with an
//! exclusive end.

/// A half-open byte range in the UTF-8 source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn merge(self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }

    pub fn len(self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(self) -> bool {
        self.len() == 0
    }
}

/// Turns byte offsets into 1-based line / code-point column positions.
#[derive(Clone, Debug)]
pub struct SourceMap {
    line_starts: Vec<usize>,
    len: usize,
}

impl SourceMap {
    pub fn new(source: &str) -> Self {
        let mut line_starts = vec![0];
        for (idx, byte) in source.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push(idx + 1);
            }
        }
        Self {
            line_starts,
            len: source.len(),
        }
    }

    /// 1-based `(line, column)` for a byte offset. Columns count code points.
    pub fn line_col(&self, source: &str, offset: usize) -> (usize, usize) {
        let offset = offset.min(self.len);
        let line_idx = match self.line_starts.binary_search(&offset) {
            Ok(idx) => idx,
            Err(idx) => idx.saturating_sub(1),
        };
        let line_start = self.line_starts[line_idx];
        let col = source
            .get(line_start..offset)
            .map(|slice| slice.chars().count() + 1)
            .unwrap_or(1);
        (line_idx + 1, col)
    }

    pub fn line_text<'a>(&self, source: &'a str, line: usize) -> &'a str {
        let idx = line.saturating_sub(1);
        let Some(&start) = self.line_starts.get(idx) else {
            return "";
        };
        let end = self
            .line_starts
            .get(idx + 1)
            .copied()
            .unwrap_or(source.len());
        source
            .get(start..end)
            .unwrap_or("")
            .trim_end_matches('\n')
            .trim_end_matches('\r')
    }
}

#[cfg(test)]
mod tests {
    use super::SourceMap;

    #[test]
    fn columns_count_unicode_code_points_not_bytes() {
        let source = "ééx";
        let map = SourceMap::new(source);
        assert_eq!(map.line_col(source, 4), (1, 3));
    }

    #[test]
    fn line_starts_are_one_based() {
        let source = "é\nabc";
        let map = SourceMap::new(source);
        assert_eq!(map.line_col(source, 3), (2, 1));
        assert_eq!(map.line_col(source, 5), (2, 3));
    }

    #[test]
    fn end_of_file_position_is_after_the_last_character() {
        let source = "a\nb";
        let map = SourceMap::new(source);
        assert_eq!(map.line_col(source, source.len()), (2, 2));
    }
}
