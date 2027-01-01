//! Dedicated audio production thread with bounded lock-free commands and latest snapshots.

use std::error::Error;
use std::fmt;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

/// Application-owned synthesis state executed only by the worker thread.
pub trait AudioWorkerProcessor: Send + 'static {
    type Command: Send + 'static;
    type Snapshot: Send + 'static;

    fn handle_command(&mut self, command: Self::Command);

    /// Produces the next bounded amount of work and optionally publishes a new snapshot.
    fn pump(&mut self) -> Option<Self::Snapshot>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioWorkerOptions {
    pub command_capacity: usize,
    pub poll_interval: Duration,
}

impl Default for AudioWorkerOptions {
    fn default() -> Self {
        Self {
            command_capacity: 256,
            poll_interval: Duration::from_millis(2),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AudioWorkerStatsSnapshot {
    pub commands_processed: u64,
    pub rejected_commands: u64,
    pub pump_calls: u64,
    pub total_pump_ns: u64,
    pub last_pump_ns: u64,
    pub max_pump_ns: u64,
    pub snapshots_published: u64,
    pub snapshots_coalesced: u64,
}

#[derive(Default)]
struct AudioWorkerStats {
    commands_processed: AtomicU64,
    rejected_commands: AtomicU64,
    pump_calls: AtomicU64,
    total_pump_ns: AtomicU64,
    last_pump_ns: AtomicU64,
    max_pump_ns: AtomicU64,
    snapshots_published: AtomicU64,
    snapshots_coalesced: AtomicU64,
}

impl AudioWorkerStats {
    fn snapshot(&self) -> AudioWorkerStatsSnapshot {
        AudioWorkerStatsSnapshot {
            commands_processed: self.commands_processed.load(Ordering::Relaxed),
            rejected_commands: self.rejected_commands.load(Ordering::Relaxed),
            pump_calls: self.pump_calls.load(Ordering::Relaxed),
            total_pump_ns: self.total_pump_ns.load(Ordering::Relaxed),
            last_pump_ns: self.last_pump_ns.load(Ordering::Relaxed),
            max_pump_ns: self.max_pump_ns.load(Ordering::Relaxed),
            snapshots_published: self.snapshots_published.load(Ordering::Relaxed),
            snapshots_coalesced: self.snapshots_coalesced.load(Ordering::Relaxed),
        }
    }
}

struct AudioWorkerShared {
    stopping: AtomicBool,
    stats: AudioWorkerStats,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioWorkerSendError {
    Full,
    Stopped,
}

impl fmt::Display for AudioWorkerSendError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full => write!(formatter, "audio worker command queue is full"),
            Self::Stopped => write!(formatter, "audio worker is stopped"),
        }
    }
}

impl Error for AudioWorkerSendError {}

/// Single-producer control handle and single-consumer snapshot handle for an audio worker.
pub struct AudioWorker<C, S> {
    commands: HeapProd<C>,
    snapshots: HeapCons<S>,
    shared: Arc<AudioWorkerShared>,
    thread: Option<JoinHandle<()>>,
}

impl<C, S> AudioWorker<C, S>
where
    C: Send + 'static,
    S: Send + 'static,
{
    pub fn spawn<P>(name: &str, options: AudioWorkerOptions, mut processor: P) -> io::Result<Self>
    where
        P: AudioWorkerProcessor<Command = C, Snapshot = S>,
    {
        let (commands, mut command_consumer) = HeapRb::new(options.command_capacity.max(1)).split();
        let (mut snapshot_producer, snapshots) = HeapRb::new(1).split();
        let shared = Arc::new(AudioWorkerShared {
            stopping: AtomicBool::new(false),
            stats: AudioWorkerStats::default(),
        });
        let worker_shared = Arc::clone(&shared);
        let poll_interval = options.poll_interval.max(Duration::from_micros(100));
        let thread = thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let mut pending_snapshot = None;
                while !worker_shared.stopping.load(Ordering::Acquire) {
                    while let Some(command) = command_consumer.try_pop() {
                        processor.handle_command(command);
                        worker_shared
                            .stats
                            .commands_processed
                            .fetch_add(1, Ordering::Relaxed);
                    }
                    if worker_shared.stopping.load(Ordering::Acquire) {
                        break;
                    }

                    let started = Instant::now();
                    let next_snapshot = processor.pump();
                    let elapsed_ns = started.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                    let stats = &worker_shared.stats;
                    stats.pump_calls.fetch_add(1, Ordering::Relaxed);
                    stats.total_pump_ns.fetch_add(elapsed_ns, Ordering::Relaxed);
                    stats.last_pump_ns.store(elapsed_ns, Ordering::Relaxed);
                    stats.max_pump_ns.fetch_max(elapsed_ns, Ordering::Relaxed);

                    if let Some(snapshot) = next_snapshot
                        && pending_snapshot.replace(snapshot).is_some()
                    {
                        stats.snapshots_coalesced.fetch_add(1, Ordering::Relaxed);
                    }
                    if let Some(snapshot) = pending_snapshot.take() {
                        match snapshot_producer.try_push(snapshot) {
                            Ok(()) => {
                                stats.snapshots_published.fetch_add(1, Ordering::Relaxed);
                            }
                            Err(snapshot) => pending_snapshot = Some(snapshot),
                        }
                    }
                    if !worker_shared.stopping.load(Ordering::Acquire) {
                        thread::park_timeout(poll_interval);
                    }
                }
            })?;
        Ok(Self {
            commands,
            snapshots,
            shared,
            thread: Some(thread),
        })
    }

    /// Enqueues one command without waiting and wakes the worker.
    pub fn send(&mut self, command: C) -> Result<(), AudioWorkerSendError> {
        if self.shared.stopping.load(Ordering::Acquire)
            || self.thread.as_ref().is_none_or(JoinHandle::is_finished)
        {
            self.shared
                .stats
                .rejected_commands
                .fetch_add(1, Ordering::Relaxed);
            return Err(AudioWorkerSendError::Stopped);
        }
        if self.commands.try_push(command).is_err() {
            self.shared
                .stats
                .rejected_commands
                .fetch_add(1, Ordering::Relaxed);
            return Err(AudioWorkerSendError::Full);
        }
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
        Ok(())
    }

    /// Drains all pending snapshots and returns only the newest one.
    pub fn latest_snapshot(&mut self) -> Option<S> {
        let mut latest = None;
        while let Some(snapshot) = self.snapshots.try_pop() {
            latest = Some(snapshot);
        }
        latest
    }

    pub fn has_snapshot(&self) -> bool {
        !self.snapshots.is_empty()
    }

    pub fn queued_commands(&self) -> usize {
        self.commands.occupied_len()
    }

    pub fn stats_snapshot(&self) -> AudioWorkerStatsSnapshot {
        self.shared.stats.snapshot()
    }

    pub fn is_running(&self) -> bool {
        !self.shared.stopping.load(Ordering::Acquire)
            && self
                .thread
                .as_ref()
                .is_some_and(|thread| !thread.is_finished())
    }

    pub fn stop(mut self) -> thread::Result<()> {
        self.shutdown()
    }
}

impl<C, S> AudioWorker<C, S> {
    fn shutdown(&mut self) -> thread::Result<()> {
        self.shared.stopping.store(true, Ordering::Release);
        let Some(thread) = self.thread.take() else {
            return Ok(());
        };
        thread.thread().unpark();
        thread.join()
    }
}

impl<C, S> Drop for AudioWorker<C, S> {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::sync::mpsc;
    use std::thread::ThreadId;

    use super::*;

    #[derive(Debug)]
    enum SequenceCommand {
        SetTarget(usize),
    }

    #[derive(Debug, Clone, Copy)]
    struct SequenceSnapshot {
        produced: u64,
        target: usize,
        thread: ThreadId,
    }

    struct SequenceProcessor {
        pcm: HeapProd<u64>,
        next: u64,
        target: usize,
    }

    impl AudioWorkerProcessor for SequenceProcessor {
        type Command = SequenceCommand;
        type Snapshot = SequenceSnapshot;

        fn handle_command(&mut self, command: Self::Command) {
            match command {
                SequenceCommand::SetTarget(target) => self.target = target,
            }
        }

        fn pump(&mut self) -> Option<Self::Snapshot> {
            let count = (self.target.saturating_sub(self.pcm.occupied_len())).min(32);
            for _ in 0..count {
                assert!(self.pcm.try_push(self.next).is_ok());
                self.next += 1;
            }
            Some(SequenceSnapshot {
                produced: self.next,
                target: self.target,
                thread: thread::current().id(),
            })
        }
    }

    fn wait_until(mut condition: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !condition() {
            assert!(Instant::now() < deadline, "worker condition timed out");
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn produces_continuous_pcm_while_ui_is_blocked() {
        let (pcm, mut consumer) = HeapRb::new(1_024).split();
        let mut worker = AudioWorker::spawn(
            "audio-worker-test",
            AudioWorkerOptions {
                poll_interval: Duration::from_millis(1),
                ..AudioWorkerOptions::default()
            },
            SequenceProcessor {
                pcm,
                next: 0,
                target: 256,
            },
        )
        .unwrap();

        thread::sleep(Duration::from_millis(30));
        wait_until(|| consumer.occupied_len() == 256);
        worker.send(SequenceCommand::SetTarget(512)).unwrap();
        wait_until(|| consumer.occupied_len() >= 512);

        let deadline = Instant::now() + Duration::from_secs(2);
        let snapshot = loop {
            if let Some(snapshot) = worker.latest_snapshot()
                && snapshot.target == 512
                && snapshot.produced >= 512
            {
                break snapshot;
            }
            assert!(Instant::now() < deadline, "latest snapshot timed out");
            thread::sleep(Duration::from_millis(1));
        };
        assert_ne!(snapshot.thread, thread::current().id());
        assert_eq!(worker.stats_snapshot().rejected_commands, 0);
        worker.stop().unwrap();
        let mut actual = Vec::with_capacity(512);
        while let Some(sample) = consumer.try_pop() {
            actual.push(sample);
        }
        assert_eq!(actual, (0..512).collect::<Vec<_>>());
    }

    #[test]
    fn commands_are_bounded_and_snapshots_coalesce_to_latest() {
        let (entered_tx, entered_rx) = mpsc::channel();
        let release = Arc::new(Barrier::new(2));

        struct BlockingProcessor {
            entered: Option<mpsc::Sender<()>>,
            release: Arc<Barrier>,
            value: u64,
        }

        impl AudioWorkerProcessor for BlockingProcessor {
            type Command = u64;
            type Snapshot = u64;

            fn handle_command(&mut self, command: Self::Command) {
                self.value = command;
            }

            fn pump(&mut self) -> Option<Self::Snapshot> {
                if let Some(entered) = self.entered.take() {
                    entered.send(()).unwrap();
                    self.release.wait();
                }
                self.value += 1;
                Some(self.value)
            }
        }

        let mut worker = AudioWorker::spawn(
            "audio-worker-blocking-test",
            AudioWorkerOptions {
                command_capacity: 2,
                poll_interval: Duration::from_millis(1),
            },
            BlockingProcessor {
                entered: Some(entered_tx),
                release: Arc::clone(&release),
                value: 0,
            },
        )
        .unwrap();
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        worker.send(1).unwrap();
        worker.send(2).unwrap();
        assert_eq!(worker.send(3), Err(AudioWorkerSendError::Full));
        assert_eq!(worker.queued_commands(), 2);
        release.wait();

        wait_until(|| worker.stats_snapshot().commands_processed == 2);
        wait_until(|| worker.has_snapshot());
        thread::sleep(Duration::from_millis(10));
        let latest = worker.latest_snapshot().unwrap();
        wait_until(|| {
            worker
                .latest_snapshot()
                .is_some_and(|snapshot| snapshot >= latest)
        });
        let stats = worker.stats_snapshot();
        assert_eq!(stats.rejected_commands, 1);
        assert!(stats.snapshots_coalesced > 0, "{stats:?}");
        worker.stop().unwrap();
    }

    #[test]
    fn drop_stops_thread_and_drops_processor() {
        struct DropProcessor(Arc<AtomicBool>);

        impl AudioWorkerProcessor for DropProcessor {
            type Command = ();
            type Snapshot = ();

            fn handle_command(&mut self, _command: Self::Command) {}

            fn pump(&mut self) -> Option<Self::Snapshot> {
                None
            }
        }

        impl Drop for DropProcessor {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }

        let dropped = Arc::new(AtomicBool::new(false));
        let worker = AudioWorker::spawn(
            "audio-worker-drop-test",
            AudioWorkerOptions::default(),
            DropProcessor(Arc::clone(&dropped)),
        )
        .unwrap();
        assert!(worker.is_running());
        drop(worker);
        assert!(dropped.load(Ordering::Acquire));
    }
}
