//! Error categories for the five-stage canonical decoding contract.

use std::fmt;

/// The stage at which parsing or validation failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorStage {
    /// Invalid UTF-8 or forbidden BOM.
    Utf8,
    /// Lexical or JSON syntax error.
    Scan,
    /// Duplicate object key after string decoding.
    DuplicateKey,
    /// Closed-schema, domain, type, reference, ordering, or dominance error.
    Schema,
    /// Lexically valid input whose canonical re-encoding differs byte for byte.
    Canonical,
}

impl ErrorStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Utf8 => "utf8",
            Self::Scan => "scan",
            Self::DuplicateKey => "duplicate-key",
            Self::Schema => "schema",
            Self::Canonical => "canonical",
        }
    }
}

/// A structured `zyqssa/0` error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SsaError {
    pub stage: ErrorStage,
    pub message: String,
    pub path: Option<String>,
    pub offset: Option<usize>,
}

impl SsaError {
    pub(crate) fn utf8(message: impl Into<String>) -> Self {
        Self {
            stage: ErrorStage::Utf8,
            message: message.into(),
            path: None,
            offset: None,
        }
    }

    pub(crate) fn scan(offset: usize, message: impl Into<String>) -> Self {
        Self {
            stage: ErrorStage::Scan,
            message: message.into(),
            path: None,
            offset: Some(offset),
        }
    }

    pub(crate) fn duplicate_key(path: impl Into<String>, key: &str) -> Self {
        Self {
            stage: ErrorStage::DuplicateKey,
            message: format!("duplicate object key after decoding: {key:?}"),
            path: Some(path.into()),
            offset: None,
        }
    }

    pub(crate) fn schema(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            stage: ErrorStage::Schema,
            message: message.into(),
            path: Some(path.into()),
            offset: None,
        }
    }

    pub(crate) fn canonical(offset: usize) -> Self {
        Self {
            stage: ErrorStage::Canonical,
            message: "input differs from its canonical re-encoding".to_string(),
            path: None,
            offset: Some(offset),
        }
    }
}

impl fmt::Display for SsaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} error", self.stage.as_str())?;
        if let Some(path) = &self.path {
            write!(f, " at {path}")?;
        }
        if let Some(offset) = self.offset {
            write!(f, " at byte {offset}")?;
        }
        write!(f, ": {}", self.message)
    }
}

impl std::error::Error for SsaError {}
