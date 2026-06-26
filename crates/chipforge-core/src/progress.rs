/// A sink for long-operation progress (bytes). UIs implement it; protocol code
/// only calls it.
pub trait ProgressSink {
    fn start(&mut self, total: u64);
    fn advance(&mut self, by: u64);
    fn finish(&mut self);
}

/// Progress sink that does nothing (default for non-interactive use and tests).
pub struct NoopProgress;

impl ProgressSink for NoopProgress {
    fn start(&mut self, _total: u64) {}
    fn advance(&mut self, _by: u64) {}
    fn finish(&mut self) {}
}
