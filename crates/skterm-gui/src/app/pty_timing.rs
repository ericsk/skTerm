//! Opt-in per-window timing. Never retain keyboard bytes, PTY data or titles.

use crate::layout::{PaneId, PollOutcome};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Samples(Vec<Duration>);

impl Samples {
    fn push(&mut self, value: Duration, window: usize, metric: &'static str) {
        self.0.push(value);
        if self.0.len() >= window {
            let [p50, p95, p99] = self.percentiles();
            tracing::info!("perf: {metric} n={window} p50={p50}us p95={p95}us p99={p99}us");
            self.0.clear();
        }
    }

    fn percentiles(&mut self) -> [u128; 3] {
        self.0.sort_unstable();
        [50, 95, 99].map(|p| self.0[(p * self.0.len()).div_ceil(100) - 1].as_micros())
    }
}

pub(super) struct PtyTiming {
    window: usize,
    poll: Samples,
    write: Samples,
    input_frame: Samples,
    pending: Option<(PaneId, Instant)>,
}

impl PtyTiming {
    pub(super) fn from_env() -> Option<Box<Self>> {
        let raw = std::env::var("SKTERM_PERF").ok()?;
        let window = raw.trim().parse::<usize>().unwrap_or(1);
        Some(Box::new(Self::new(if window <= 1 {
            120
        } else {
            window.min(4096)
        })))
    }

    fn new(window: usize) -> Self {
        Self {
            window,
            poll: Samples::default(),
            write: Samples::default(),
            input_frame: Samples::default(),
            pending: None,
        }
    }

    /// Includes dequeue, parsing and synchronous replies. Don't let empty
    /// liveness checks swamp the distribution of productive polls.
    pub(super) fn measure_poll(
        timing: Option<&mut Self>,
        poll: impl FnOnce() -> PollOutcome,
    ) -> PollOutcome {
        let Some(timing) = timing else { return poll() };
        let start = Instant::now();
        let outcome = poll();
        if outcome.any_output {
            timing.poll.push(start.elapsed(), timing.window, "pty_poll");
        }
        outcome
    }

    pub(super) fn write_input(
        timing: Option<&mut Self>,
        pane: PaneId,
        term: &skterm_core::Terminal,
        bytes: &[u8],
    ) -> anyhow::Result<()> {
        let Some(timing) = timing else {
            return term.write_to_pty(bytes);
        };
        let start = Instant::now();
        term.write_to_pty(bytes)?;
        timing.wrote(pane, start, start.elapsed());
        Ok(())
    }

    fn wrote(&mut self, pane: PaneId, start: Instant, elapsed: Duration) {
        self.write.push(elapsed, self.window, "pty_write");
        // Several keys may share one presented frame. Keep the first input.
        if self.pending.is_none_or(|(id, since)| {
            id != pane || start.saturating_duration_since(since) > Duration::from_secs(2)
        }) {
            self.pending = Some((pane, start));
        }
    }

    /// Estimate only: a PTY does not tag an echo with its originating key.
    /// A sibling's output, an unrelated repaint without fresh output, or a
    /// failed surface acquisition must not satisfy the pending sample.
    pub(super) fn presented(&mut self, pane: PaneId, last_output: Instant, now: Instant) {
        let Some((id, start)) = self.pending else {
            return;
        };
        let latency = now.saturating_duration_since(start);
        if latency > Duration::from_secs(2) {
            self.pending = None;
        } else if pane == id && last_output >= start {
            self.input_frame
                .push(latency, self.window, "input_to_output_frame");
            self.pending = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_fresh_output_from_the_same_pane_completes_a_sample() {
        let at = Instant::now();
        let mut timing = PtyTiming::new(5);
        let later = at + Duration::from_millis(10);
        timing.wrote(1, at, Duration::ZERO);
        timing.wrote(1, later, Duration::ZERO);
        timing.presented(2, later, later);
        timing.presented(1, at - Duration::from_millis(1), later);
        assert!(timing.input_frame.0.is_empty());
        timing.presented(1, later, later);
        timing.presented(1, later, later);
        assert_eq!(timing.input_frame.0, [Duration::from_millis(10)]);
        timing.wrote(1, later, Duration::ZERO);
        timing.presented(1, later, later + Duration::from_secs(3));
        assert!(timing.pending.is_none());
        assert_eq!(timing.input_frame.0.len(), 1);
    }

    #[test]
    fn percentiles_use_nearest_rank_and_reset_at_window() {
        let mut samples = Samples((1..=100).rev().map(Duration::from_micros).collect());
        assert_eq!(samples.percentiles(), [50, 95, 99]);
        samples.push(Duration::ZERO, 101, "test");
        assert!(samples.0.is_empty());
        let mut timing = PtyTiming::new(10);
        PtyTiming::measure_poll(Some(&mut timing), PollOutcome::default);
        assert!(timing.poll.0.is_empty());
    }
}
