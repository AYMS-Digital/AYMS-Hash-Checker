//! Hash calculations for files, running on background threads.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;

use ayms_hash_checker::hashing::{self, HashError, HashResults};

/// A file chosen by the user.
pub struct SelectedFile {
    pub path: PathBuf,
    pub size_bytes: Option<u64>,
}

impl SelectedFile {
    pub fn new(path: PathBuf) -> Self {
        let size_bytes = std::fs::metadata(&path).ok().map(|metadata| metadata.len());
        Self { path, size_bytes }
    }

    /// File name without the directory, as shown and written into exports.
    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string())
    }
}

/// A hash calculation running on a background thread.
pub struct RunningJob {
    total_bytes: u64,
    processed_bytes: Arc<AtomicU64>,
    cancel_requested: Arc<AtomicBool>,
    started_at: Instant,
    result_receiver: Receiver<Result<HashResults, HashError>>,
}

impl RunningJob {
    fn start(path: &Path, total_bytes: u64, ctx: &egui::Context) -> Self {
        let processed_bytes = Arc::new(AtomicU64::new(0));
        let cancel_requested = Arc::new(AtomicBool::new(false));
        let (result_sender, result_receiver) = mpsc::channel();

        let thread_path = path.to_path_buf();
        let thread_processed_bytes = Arc::clone(&processed_bytes);
        let thread_cancel_requested = Arc::clone(&cancel_requested);
        let repaint_context = ctx.clone();
        thread::spawn(move || {
            let result = hashing::hash_file(
                &thread_path,
                &thread_processed_bytes,
                &thread_cancel_requested,
            );
            // The receiver is gone if the job was replaced in the meantime;
            // the result is no longer needed then.
            let _ = result_sender.send(result);
            repaint_context.request_repaint();
        });

        Self {
            total_bytes,
            processed_bytes,
            cancel_requested,
            started_at: Instant::now(),
            result_receiver,
        }
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    pub fn processed_bytes(&self) -> u64 {
        self.processed_bytes.load(Ordering::Relaxed)
    }

    pub fn elapsed(&self) -> Duration {
        self.started_at.elapsed()
    }

    /// Fraction between 0.0 and 1.0 for the progress bar.
    pub fn progress(&self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        (self.processed_bytes() as f64 / self.total_bytes as f64).clamp(0.0, 1.0) as f32
    }

    fn cancel(&self) {
        self.cancel_requested.store(true, Ordering::Relaxed);
    }
}

impl Drop for RunningJob {
    /// Stops the background thread when the job is replaced or the
    /// window is closed. Harmless if the thread has already finished.
    fn drop(&mut self) {
        self.cancel();
    }
}

/// State of the hash calculation for one file.
pub enum JobState {
    /// No file has been selected yet.
    Idle,
    Running(RunningJob),
    Finished(HashResults),
    Failed(String),
    Cancelled,
}

impl JobState {
    pub fn results(&self) -> Option<&HashResults> {
        match self {
            JobState::Finished(results) => Some(results),
            _ => None,
        }
    }

    pub fn is_running(&self) -> bool {
        matches!(self, JobState::Running(_))
    }

    pub fn cancel(&self) {
        if let JobState::Running(job) = self {
            job.cancel();
        }
    }

    /// Takes over the result of a finished background calculation.
    pub fn poll(&mut self) {
        let JobState::Running(job) = self else {
            return;
        };
        let next_state = match job.result_receiver.try_recv() {
            Ok(Ok(results)) => JobState::Finished(results),
            Ok(Err(HashError::Cancelled)) => JobState::Cancelled,
            Ok(Err(HashError::Io(error))) => JobState::Failed(error.to_string()),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => JobState::Failed(String::new()),
        };
        *self = next_state;
    }
}

/// A selected file together with the calculation of its hashes.
pub struct FileSlot {
    pub selected: Option<SelectedFile>,
    pub job: JobState,
}

impl Default for FileSlot {
    fn default() -> Self {
        Self {
            selected: None,
            job: JobState::Idle,
        }
    }
}

impl FileSlot {
    /// Selects `path` and starts calculating its hashes. A calculation that
    /// is still running for the previous file is cancelled.
    pub fn select(&mut self, path: PathBuf, ctx: &egui::Context) {
        let selected = SelectedFile::new(path);
        let job = RunningJob::start(&selected.path, selected.size_bytes.unwrap_or(0), ctx);
        self.job = JobState::Running(job);
        self.selected = Some(selected);
    }
}
