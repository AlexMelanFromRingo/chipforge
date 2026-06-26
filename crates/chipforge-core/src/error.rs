use thiserror::Error;

/// Result alias used throughout chipforge.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors surfaced by chipforge crates.
#[derive(Debug, Error)]
pub enum Error {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("operation timed out")]
    Timeout,
    #[error("protocol error: {0}")]
    Protocol(String),
    #[error("failed to sync with device")]
    Sync,
    #[error("unsupported chip: {0}")]
    UnsupportedChip(String),
    #[error("serial error: {0}")]
    Serial(String),
    #[error("verification failed: {0}")]
    Verify(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_messages_are_stable() {
        assert_eq!(Error::Timeout.to_string(), "operation timed out");
        assert_eq!(Error::Sync.to_string(), "failed to sync with device");
        assert_eq!(
            Error::Protocol("bad len".into()).to_string(),
            "protocol error: bad len"
        );
    }

    #[test]
    fn io_error_converts() {
        let e: Error = std::io::Error::new(std::io::ErrorKind::TimedOut, "x").into();
        assert!(matches!(e, Error::Io(_)));
    }
}
