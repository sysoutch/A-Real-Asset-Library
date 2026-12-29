//! One thread that scans one folder after the other.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use asset_library_core::scan::{scan, Outcome, Progress, Stage, Summary};
use asset_library_core::{database, libraries};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// How often the window hears of progress.
const TELL_EVERY: Duration = Duration::from_millis(100);

/// A folder in which something always changes is not scanned without end. After a scan
/// that nobody asked for, it rests so many times as long as the scan took.
const REST: u32 = 10;
const LONGEST_REST: Duration = Duration::from_secs(5 * 60);

/// What the window shows of the scans.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub current: Option<Current>,
    pub waiting: Vec<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Current {
    pub root_id: i64,
    pub path: String,
    pub progress: Progress,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Finished {
    root_id: i64,
    path: String,
    summary: Option<Summary>,
    error: Option<String>,
    /// Somebody asked for it, so somebody wants to hear how it went.
    asked: bool,
}

struct Job {
    root_id: i64,
    everything: bool,
    asked: bool,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<Job>,
    current: Option<Current>,
    /// Until when each folder rests.
    rests: HashMap<i64, Instant>,
}

impl Queue {
    /// When a job may start. `None` if it may now.
    fn rest_of(&self, job: &Job) -> Option<Instant> {
        self.rests.get(&job.root_id).copied().filter(|until| !job.asked && *until > Instant::now())
    }
}

pub struct Scanner {
    queue: Mutex<Queue>,
    more: Condvar,
    stop: AtomicBool,
    app: AppHandle,
}

impl Scanner {
    pub fn start(app: AppHandle, database: PathBuf) -> Arc<Self> {
        let scanner = Arc::new(Self {
            queue: Mutex::default(),
            more: Condvar::new(),
            stop: AtomicBool::new(false),
            app,
        });
        let own = scanner.clone();
        std::thread::Builder::new()
            .name("scanner".into())
            .spawn(move || own.work(database))
            .expect("the system can start a thread");
        scanner
    }

    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn status(&self) -> Status {
        let queue = self.queue();
        Status {
            current: queue.current.clone(),
            waiting: queue.waiting.iter().filter(|job| queue.rest_of(job).is_none()).map(|job| job.root_id).collect(),
        }
    }

    fn tell(&self) {
        self.app.emit("scan-status", self.status()).ok();
    }

    /// Puts a folder in line on the program's own account.
    pub fn add(&self, root_id: i64, everything: bool) {
        self.put(Job { root_id, everything, asked: false });
    }

    /// The same because the user wants it.
    pub fn ask(&self, root_id: i64, everything: bool) {
        self.put(Job { root_id, everything, asked: true });
    }

    fn put(&self, job: Job) {
        {
            let mut queue = self.queue();
            match queue.waiting.iter_mut().find(|other| other.root_id == job.root_id) {
                Some(other) => {
                    other.everything |= job.everything;
                    other.asked |= job.asked;
                }
                None => queue.waiting.push_back(job),
            }
        }
        self.more.notify_one();
        self.tell();
    }

    pub fn stop(&self) {
        {
            let mut queue = self.queue();
            queue.waiting.clear();
            if queue.current.is_some() {
                self.stop.store(true, Ordering::Relaxed);
            }
        }
        self.tell();
    }

    /// Lets go of a folder that is about to be removed or changed.
    pub fn leave(&self, root_id: i64) {
        let mut queue = self.queue();
        queue.waiting.retain(|job| job.root_id != root_id);
        if queue.current.as_ref().is_some_and(|current| current.root_id == root_id) {
            self.stop.store(true, Ordering::Relaxed);
            while queue.current.as_ref().is_some_and(|current| current.root_id == root_id) {
                queue = self.more.wait(queue).unwrap_or_else(PoisonError::into_inner);
            }
        }
    }

    fn work(&self, database: PathBuf) {
        let mut db = match database::open(&database) {
            Ok(db) => db,
            Err(error) => {
                eprintln!("The scanner cannot open the database: {error}");
                return;
            }
        };
        loop {
            let job = self.next();
            let path = libraries::root_path(&db, job.root_id);
            let Ok(path) = path.map(|path| path.display().to_string()) else {
                self.finish();
                continue;
            };
            let start = Progress { stage: Stage::Looking, done: 0, total: 0 };
            self.show(job.root_id, &path, start);
            self.tell();
            let started = Instant::now();
            let mut told = started;
            let result = scan(&mut db, job.root_id, job.everything, &self.stop, &mut |progress| {
                self.show(job.root_id, &path, progress);
                if told.elapsed() >= TELL_EVERY {
                    told = Instant::now();
                    self.tell();
                }
            });
            let rest = (started.elapsed() * REST).min(LONGEST_REST);
            self.queue().rests.insert(job.root_id, Instant::now() + rest);
            self.finish();
            let (summary, error) = match result {
                Ok(summary) => (Some(summary), None),
                Err(error) => (None, Some(error.to_string())),
            };
            let changed = summary.as_ref().is_none_or(|summary| {
                summary.changed_anything() || job.everything || summary.outcome == Outcome::Offline
            });
            // Also the time of the last scan is news for the list of libraries.
            self.app.emit("libraries-changed", changed).ok();
            let finished =
                Finished { root_id: job.root_id, path, summary, error, asked: job.asked };
            self.app.emit("scan-finished", finished).ok();
            self.tell();
        }
    }

    fn next(&self) -> Job {
        let mut queue = self.queue();
        loop {
            let ready = queue.waiting.iter().position(|job| queue.rest_of(job).is_none());
            if let Some(job) = ready.and_then(|place| queue.waiting.remove(place)) {
                self.stop.store(false, Ordering::Relaxed);
                queue.current = Some(Current {
                    root_id: job.root_id,
                    path: String::new(),
                    progress: Progress { stage: Stage::Looking, done: 0, total: 0 },
                });
                return job;
            }
            let next = queue.waiting.iter().filter_map(|job| queue.rest_of(job)).min();
            queue = match next {
                Some(until) => {
                    let rest = until.saturating_duration_since(Instant::now());
                    self.more.wait_timeout(queue, rest).unwrap_or_else(PoisonError::into_inner).0
                }
                None => self.more.wait(queue).unwrap_or_else(PoisonError::into_inner),
            };
        }
    }

    fn show(&self, root_id: i64, path: &str, progress: Progress) {
        self.queue().current = Some(Current { root_id, path: path.into(), progress });
    }

    fn finish(&self) {
        self.queue().current = None;
        self.more.notify_all();
    }
}
