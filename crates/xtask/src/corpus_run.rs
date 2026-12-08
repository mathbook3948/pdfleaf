use std::error::Error;
use std::fs;
use std::panic;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use crate::corpus::Row;
use crate::corpus::Source;

const FILE_THREAD_STACK: usize = 64 << 20;
const MAX_DEPTH: usize = 16;

#[derive(Debug, PartialEq, Eq)]
pub struct Reading {
    pub outcome: String,
    pub pages: usize,
    pub bytes: usize,
}

/// Opens the PDF in `bytes` and renders every page, naming the outcome as `ok` or the
/// `ErrorKind`.
pub fn read(bytes: Vec<u8>) -> Reading {
    let failed = |error: pdfleaf::Error| Reading {
        outcome: format!("{:?}", error.kind()),
        pages: 0,
        bytes: 0,
    };
    let document = match pdfleaf::Document::from_bytes(bytes) {
        Ok(document) => document,
        Err(error) => return failed(error),
    };
    match document.markdown(..) {
        Ok(markdown) => Reading {
            outcome: "ok".into(),
            pages: document.page_count(),
            bytes: markdown.len(),
        },
        Err(error) => failed(error),
    }
}

/// Reads `bytes` on a thread of its own and names the outcome `panic` when the read panics and
/// `timeout` when it takes longer than `limit`. A timed out thread is left running.
pub fn read_with_limit(bytes: Vec<u8>, limit: Duration) -> Reading {
    let (sender, receiver) = mpsc::channel();
    let spawned = thread::Builder::new()
        .stack_size(FILE_THREAD_STACK)
        .spawn(move || {
            let reading = panic::catch_unwind(|| read(bytes)).unwrap_or_else(|_| Reading {
                outcome: "panic".into(),
                pages: 0,
                bytes: 0,
            });
            let _ = sender.send(reading);
        });
    let outcome = |name: &str| Reading {
        outcome: name.into(),
        pages: 0,
        bytes: 0,
    };
    if spawned.is_err() {
        return outcome("spawn-failed");
    }
    receiver
        .recv_timeout(limit)
        .unwrap_or_else(|_| outcome("timeout"))
}

/// Every `.pdf` file under `root`, sorted by path.
pub fn find_pdfs(root: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut found = Vec::new();
    let mut pending = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = pending.pop() {
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.is_dir() && depth < MAX_DEPTH {
                pending.push((path, depth + 1));
            } else if path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
            {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Reads every PDF of `source` found under `root` on as many threads as the machine has.
pub fn run_source(
    source: &Source,
    root: &Path,
    limit: Duration,
) -> Result<Vec<Row>, Box<dyn Error>> {
    let files = find_pdfs(&root.join(&source.path))?;
    let next = AtomicUsize::new(0);
    let rows = Mutex::new(Vec::with_capacity(files.len()));
    let workers = thread::available_parallelism().map_or(1, |count| count.get());
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(path) = files.get(index) else {
                        break;
                    };
                    let row = read_file(source, root, path, limit);
                    rows.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(row);
                }
            });
        }
    });
    let mut rows = rows.into_inner().unwrap_or_else(PoisonError::into_inner);
    rows.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(rows)
}

fn read_file(source: &Source, root: &Path, path: &Path, limit: Duration) -> Row {
    let relative = path
        .strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    let started = Instant::now();
    let reading = match fs::read(path) {
        Ok(bytes) => read_with_limit(bytes, limit),
        Err(_) => Reading {
            outcome: "Io".into(),
            pages: 0,
            bytes: 0,
        },
    };
    Row {
        source: source.name.clone(),
        path: relative,
        outcome: reading.outcome,
        pages: reading.pages,
        bytes: reading.bytes,
        milliseconds: started.elapsed().as_millis(),
    }
}

#[cfg(test)]
#[path = "corpus_run.test.rs"]
mod tests;
