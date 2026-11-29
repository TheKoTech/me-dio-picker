//! Preview pipeline: background decoding of tile-sized frames, with a disk cache.
//! Why this shape (QOI cache, 2 low-priority threads, skip unwanted jobs): docs/DECISIONS.md,
//! "library scan and gallery grid".

use crate::media::{self, Frame};
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

const THREADS: usize = 2;
/// Bump when the cache file layout changes; old files are then ignored.
const CACHE_VERSION: u32 = 1;

/// Default cache folder: `~/.cache/me-dio-picker/previews` on Linux.
pub fn default_cache_dir() -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("", "", "me-dio-picker")?;
    Some(dirs.cache_dir().join("previews"))
}

struct Job {
    id: usize,
    path: PathBuf,
    w: u32,
    h: u32,
}

/// A finished job: `None` frames when the file can't be decoded.
pub struct Loaded {
    pub id: usize,
    /// The requested size, `[w, h]` in pixels, to tell results of an older request apart.
    pub size: [u32; 2],
    pub frames: Option<Vec<Frame>>,
}

/// Decodes previews on background threads. Results arrive through [`Previews::try_recv`].
pub struct Previews {
    jobs: mpsc::Sender<Job>,
    done: mpsc::Receiver<Loaded>,
    wanted: Arc<Mutex<HashSet<usize>>>,
}

impl Previews {
    /// `on_loaded` runs on a worker thread after each result (the UI uses it to request a repaint).
    pub fn new(cache_dir: Option<PathBuf>, on_loaded: impl Fn() + Send + Sync + 'static) -> Self {
        let (jobs, job_rx) = mpsc::channel::<Job>();
        let (done_tx, done) = mpsc::channel();
        let job_rx = Arc::new(Mutex::new(job_rx));
        let wanted = Arc::new(Mutex::new(HashSet::new()));
        let on_loaded = Arc::new(on_loaded);
        for _ in 0..THREADS {
            let (job_rx, done_tx, wanted) = (job_rx.clone(), done_tx.clone(), wanted.clone());
            let (cache_dir, on_loaded) = (cache_dir.clone(), on_loaded.clone());
            std::thread::spawn(move || {
                lower_priority();
                loop {
                    let Ok(job) = job_rx.lock().unwrap().recv() else {
                        return;
                    };
                    if !wanted.lock().unwrap().contains(&job.id) {
                        continue; // scrolled away before a worker got to it
                    }
                    let frames = load(cache_dir.as_deref(), &job.path, job.w, job.h);
                    let loaded = Loaded {
                        id: job.id,
                        size: [job.w, job.h],
                        frames,
                    };
                    if done_tx.send(loaded).is_err() {
                        return;
                    }
                    on_loaded();
                }
            });
        }
        Self { jobs, done, wanted }
    }

    /// Replace the set of ids still worth decoding. Call before [`Previews::request`].
    pub fn set_wanted(&self, ids: HashSet<usize>) {
        *self.wanted.lock().unwrap() = ids;
    }

    /// Queue a preview of `path` at `w` x `h` pixels.
    pub fn request(&self, id: usize, path: PathBuf, w: u32, h: u32) {
        let _ = self.jobs.send(Job { id, path, w, h });
    }

    pub fn try_recv(&self) -> Option<Loaded> {
        self.done.try_recv().ok()
    }
}

/// Decoding must never compete with the UI or other apps.
fn lower_priority() {
    #[cfg(target_os = "linux")]
    // SAFETY: plain syscalls on the calling thread; no memory is shared.
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, libc::gettid() as libc::id_t, 19);
    }
}

fn load(cache_dir: Option<&Path>, path: &Path, w: u32, h: u32) -> Option<Vec<Frame>> {
    let cache = cache_dir.and_then(|dir| cache_file(dir, path, w, h));
    if let Some(frames) = cache.as_deref().and_then(read_cache) {
        return Some(frames);
    }
    let frames = media::decode_preview(path, w, h)?;
    if let Some(file) = cache {
        write_cache(&file, &frames);
    }
    Some(frames)
}

/// Keyed by path, modification time, file length and pixel size, so an edited file gets a new entry.
fn cache_file(dir: &Path, path: &Path, w: u32, h: u32) -> Option<PathBuf> {
    let meta = std::fs::metadata(path).ok()?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (path, meta.modified().ok()?, meta.len(), w, h).hash(&mut hasher);
    Some(dir.join(format!("v{CACHE_VERSION}-{:016x}.bin", hasher.finish())))
}

// File layout: u32 frame count, then per frame: u32 delay ms, u32 byte length, QOI bytes. Little endian.

fn read_cache(file: &Path) -> Option<Vec<Frame>> {
    let bytes = std::fs::read(file).ok()?;
    let u32_at = |i: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(i..i + 4)?.try_into().ok()?))
    };
    let count = u32_at(0)?;
    let mut i = 4;
    let mut frames = Vec::new();
    for _ in 0..count {
        let (ms, len) = (u32_at(i)?, u32_at(i + 4)? as usize);
        let (header, rgba) = qoi::decode_to_vec(bytes.get(i + 8..i + 8 + len)?).ok()?;
        frames.push(Frame {
            size: [header.width, header.height],
            rgba,
            delay: Duration::from_millis(ms.into()),
        });
        i += 8 + len;
    }
    Some(frames)
}

fn write_cache(file: &Path, frames: &[Frame]) {
    let mut bytes = (frames.len() as u32).to_le_bytes().to_vec();
    for frame in frames {
        let Ok(qoi) = qoi::encode_to_vec(&frame.rgba, frame.size[0], frame.size[1]) else {
            return;
        };
        bytes.extend((frame.delay.as_millis() as u32).to_le_bytes());
        bytes.extend((qoi.len() as u32).to_le_bytes());
        bytes.extend(qoi);
    }
    // Write then rename, so a crash never leaves a half-written entry.
    let tmp = file.with_extension(format!("tmp{}", std::process::id()));
    let ok = file
        .parent()
        .is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
        && std::fs::write(&tmp, bytes).is_ok();
    if ok {
        let _ = std::fs::rename(&tmp, file);
    }
}
