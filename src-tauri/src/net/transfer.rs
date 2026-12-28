// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A download that gets there: every file the launcher takes from the internet to the disk comes
//! through [`fetch`].
//!
//! - A connection that brings nothing for [`Pace::stall`] is given up. The next one goes on where
//!   the file stopped (a ranged request), on a connection of its own and with a link of its own
//!   ([`Source::open`]), after pauses that grow to [`PAUSES`]' last.
//! - What came is kept beside the file as `<name>.<checksum>.part`, with the SHA-256 of each of its
//!   blocks: after a restart it is read again, and what is not as it was written is loaded again,
//!   from the first such block on. Another version has another checksum, so it never goes on with
//!   this one's part.
//! - The whole file is checked before it gets its name.
//! - Two downloads of one file never run at once: the second waits for the first and finds its file.
//!
//! The reading is done on a thread of its own, so nothing a network can do (a name that is not
//! resolved, a connection that never answers) holds up the one that waits: it hears of Stop at once.

use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ring::digest::{Context, SHA256};

mod hooks;
mod part;
mod source;

pub(crate) use hooks::{hooked, Hooks};
pub(crate) use source::{get, miss_of, Miss, Plain, Source};

use part::Part;

/// The pauses between two tries that bring nothing. The last one stays: soon enough that a network
/// that is back is used at once.
const PAUSES: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(15),
];
/// How often a wait looks whether it was stopped.
const LOOK: Duration = Duration::from_millis(100);
/// How often in a row a server may refuse the file before that is its answer: a link that expired is
/// refused once.
const REFUSALS: usize = 4;
/// What a folder says that takes no file.
const NOT_WRITABLE: [std::io::ErrorKind; 4] = [
    std::io::ErrorKind::PermissionDenied,
    std::io::ErrorKind::NotFound,
    std::io::ErrorKind::StorageFull,
    std::io::ErrorKind::ReadOnlyFilesystem,
];
/// How much is read at a time, and how many such pieces wait to be written.
const CHUNK: usize = 256 * 1024;
const CHUNKS_WAITING: usize = 8;
/// What a stopped download ends with, as a stopped job does.
pub(crate) const STOPPED: &str = "stopped";

/// How long is waited for what.
#[derive(Clone, Copy)]
pub(crate) struct Pace {
    /// For the next bytes.
    stall: Duration,
    /// For the first answer: a link is asked for first.
    open: Duration,
    pauses: &'static [Duration],
}

const PACE: Pace = Pace {
    stall: Duration::from_secs(20),
    open: Duration::from_secs(45),
    pauses: &PAUSES,
};

/// What is downloaded.
#[derive(Clone, Copy)]
pub(crate) struct Wanted<'a> {
    pub name: &'a str,
    /// Its size, when it is known before.
    pub size: Option<u64>,
    /// The most bytes taken.
    pub max: u64,
    /// Its SHA-256 in hex, when it is known before. Without one a part is not kept over a restart.
    pub sha256: Option<&'a str>,
}

/// Downloads `wanted` from `source` to `to` and returns its SHA-256. `got` hears the bytes there are
/// and the file's size, often. What is asked of the thread it runs on is in [`hooked`].
pub(crate) fn fetch(
    wanted: &Wanted,
    to: &Path,
    source: Arc<dyn Source>,
    got: &dyn Fn(u64, Option<u64>),
) -> Result<String, String> {
    hooks::with(|hooks| fetch_at(wanted, to, source, got, hooks, PACE))
}

fn fetch_at(
    wanted: &Wanted,
    to: &Path,
    source: Arc<dyn Source>,
    got: &dyn Fn(u64, Option<u64>),
    hooks: &Hooks,
    pace: Pace,
) -> Result<String, String> {
    (hooks.downloading)(true);
    let result = Turn::take(to, hooks).and_then(|_turn| {
        // Another download of the same file ended while this one waited.
        if let Some(sha256) = wanted.sha256.filter(|sha256| is(to, sha256)) {
            return Ok(sha256.to_ascii_lowercase());
        }
        Transfer {
            wanted,
            source,
            got,
            hooks,
            pace,
        }
        .run(to)
    });
    (hooks.downloading)(false);
    result
}

/// One download at a time of each file: in this program by a list, among programs by a file.
struct Turn {
    file: PathBuf,
    lock: Option<crate::platform::Turn>,
}

static RUNNING: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);

impl Turn {
    fn take(to: &Path, hooks: &Hooks) -> Result<Self, String> {
        loop {
            {
                let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
                if running.get_or_insert_default().insert(to.to_owned()) {
                    break;
                }
            }
            pause(LOOK, hooks)?;
        }
        let mut turn = Self {
            file: to.to_owned(),
            lock: None,
        };
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder).map_err(not_written)?;
        }
        let lock = with_ending(to, "lock");
        let mut refused = 0;
        loop {
            turn.lock = crate::platform::Turn::take(&lock, Duration::ZERO);
            if turn.lock.is_some() {
                break;
            }
            // Held by another download, or not to be written at all: a full disk, a folder that is
            // locked.
            match File::options()
                .write(true)
                .create(true)
                .truncate(false)
                .open(&lock)
            {
                Err(error) if NOT_WRITABLE.contains(&error.kind()) => refused += 1,
                _ => refused = 0,
            }
            if refused >= REFUSALS {
                return Err(msg_str!(
                    "The download could not be written: the folder is locked or the disk is full."
                )
                .into());
            }
            pause(LOOK, hooks)?;
        }
        Ok(turn)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.lock = None;
        // Not while another program holds it.
        let _ = std::fs::remove_file(with_ending(&self.file, "lock"));
        let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(running) = running.as_mut() {
            running.remove(&self.file);
        }
    }
}

fn with_ending(file: &Path, ending: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".");
    name.push(ending);
    PathBuf::from(name)
}

/// Waits, but not past a Stop.
fn pause(wait: Duration, hooks: &Hooks) -> Result<(), String> {
    let since = Instant::now();
    loop {
        if (hooks.stopped)() {
            return Err(STOPPED.into());
        }
        let left = wait.saturating_sub(since.elapsed());
        if left.is_zero() {
            return Ok(());
        }
        std::thread::sleep(left.min(LOOK));
    }
}

/// What the reading thread tells.
enum Told {
    /// The answer began: the byte it starts at, and the whole file's size.
    Open(u64, Option<u64>),
    Bytes(Vec<u8>),
    End,
    Miss(Miss),
}

struct Transfer<'a> {
    wanted: &'a Wanted<'a>,
    source: Arc<dyn Source>,
    got: &'a dyn Fn(u64, Option<u64>),
    hooks: &'a Hooks,
    pace: Pace,
}

/// How a connection ended.
enum Ended {
    /// All bytes are there.
    Whole,
    /// Something is missing: why, and how long the server asks to wait.
    Short(String, Option<Duration>),
    Refused(String),
}

impl Transfer<'_> {
    fn run(&self, to: &Path) -> Result<String, String> {
        let mut part = Part::open(to, self.wanted.sha256)?;
        let mut size = self.wanted.size;
        // A file that is not what it should be once whole is loaded once more, from its start.
        let mut again = true;
        let (mut failed, mut refused) = (0, 0);
        let mut last = Instant::now();
        loop {
            let before = part.len();
            let ended = match size {
                Some(size) if part.len() == size => Ended::Whole,
                _ => self.connect(&mut part, &mut size)?,
            };
            if part.len() > before {
                (failed, refused, last) = (0, 0, Instant::now());
            }
            let (why, wait) = match ended {
                Ended::Whole => {
                    let sha256 = part.sha256();
                    if (self.wanted.sha256)
                        .is_none_or(|wanted| wanted.eq_ignore_ascii_case(&sha256))
                    {
                        part.finish(to)?;
                        return Ok(sha256);
                    }
                    part.clear()?;
                    if !std::mem::take(&mut again) {
                        part.remove();
                        return Err(not_as_listed(self.wanted.name));
                    }
                    continue;
                }
                Ended::Refused(why) => {
                    refused += 1;
                    if refused >= REFUSALS {
                        return Err(why);
                    }
                    (why, None)
                }
                Ended::Short(why, wait) => (why, wait),
            };
            if (self.hooks.patience).is_some_and(|patience| last.elapsed() >= patience) {
                return Err(why);
            }
            let pauses = self.pace.pauses;
            let wait = wait.unwrap_or(pauses[failed.min(pauses.len() - 1)]);
            // The first new connection is made without a word: most breaks end with it.
            if failed > 0 {
                (self.hooks.waits)(Some(&why));
            }
            failed += 1;
            pause(wait, self.hooks)?;
        }
    }

    /// One connection, for as long as it brings something.
    fn connect(&self, part: &mut Part, size: &mut Option<u64>) -> Result<Ended, String> {
        let told = read_from(self.source.clone(), part.len())?;
        let mut heard = Instant::now();
        let mut patience = self.pace.open;
        loop {
            if (self.hooks.stopped)() {
                return Err(STOPPED.into());
            }
            let next = match told.recv_timeout(LOOK) {
                Ok(next) => next,
                Err(RecvTimeoutError::Timeout) if heard.elapsed() < patience => continue,
                Err(_) => return Ok(Ended::Short(no_connection(), None)),
            };
            heard = Instant::now();
            patience = self.pace.stall;
            match next {
                Told::Open(from, whole) => {
                    if from != part.len() {
                        // It sends everything again, or something else.
                        part.clear()?;
                        if from != 0 {
                            return Ok(Ended::Short(no_connection(), None));
                        }
                    }
                    if let (Some(size), Some(whole)) = (*size, whole) {
                        if size != whole {
                            part.clear()?;
                            return Ok(Ended::Refused(not_as_listed(self.wanted.name)));
                        }
                    }
                    *size = size.or(whole);
                    if size.is_some_and(|size| size > self.wanted.max) {
                        return Err(too_large(self.wanted.name));
                    }
                }
                Told::Bytes(bytes) => {
                    (self.hooks.waits)(None);
                    let most = size.unwrap_or(self.wanted.max);
                    if part.len() + bytes.len() as u64 > most {
                        part.clear()?;
                        return Ok(Ended::Refused(too_large(self.wanted.name)));
                    }
                    part.write(&bytes)?;
                    (self.got)(part.len(), *size);
                }
                Told::End => {
                    return Ok(match *size {
                        Some(size) if part.len() < size => Ended::Short(no_connection(), None),
                        // Without a size the end of the answer is the end of the file.
                        _ => Ended::Whole,
                    });
                }
                Told::Miss(Miss::Away(why)) => return Ok(Ended::Short(why, None)),
                Told::Miss(Miss::Wait(why, wait)) => return Ok(Ended::Short(why, Some(wait))),
                Told::Miss(Miss::Refused(why)) => return Ok(Ended::Refused(why)),
                // Its checksum tells whether that is the whole of it.
                Told::Miss(Miss::NoMore) if size.is_none() => return Ok(Ended::Whole),
                Told::Miss(Miss::NoMore) => {
                    part.clear()?;
                    return Ok(Ended::Refused(not_as_listed(self.wanted.name)));
                }
                Told::Miss(Miss::Never(why)) => return Err(why),
            }
        }
    }
}

/// Reads the file from byte `from` on, on a thread that ends with the connection or when nobody
/// listens any more.
fn read_from(source: Arc<dyn Source>, from: u64) -> Result<Receiver<Told>, String> {
    let (tell, told) = sync_channel(CHUNKS_WAITING);
    std::thread::Builder::new()
        .name("romevi-download".into())
        .spawn(move || {
            let last = match source.open(from) {
                Ok(answer) => read_answer(answer, from, &tell),
                Err(miss) => Told::Miss(miss),
            };
            let _ = tell.send(last);
        })
        .map_err(|error| error.to_string())?;
    Ok(told)
}

fn read_answer(answer: ureq::Response, from: u64, tell: &SyncSender<Told>) -> Told {
    let (from, size) = source::range_of(&answer, from);
    if tell.send(Told::Open(from, size)).is_err() {
        return Told::End;
    }
    let mut reader = answer.into_reader();
    loop {
        let mut chunk = vec![0; CHUNK];
        match reader.read(&mut chunk) {
            Ok(0) => return Told::End,
            Ok(read) => {
                chunk.truncate(read);
                if tell.send(Told::Bytes(chunk)).is_err() {
                    return Told::End;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return Told::Miss(Miss::Away(no_connection())),
        }
    }
}

/// Whether the file at `path` has this SHA-256.
fn is(path: &Path, sha256: &str) -> bool {
    path.is_file()
        && File::open(path)
            .ok()
            .and_then(|file| sha256_of(file).ok())
            .is_some_and(|found| found.eq_ignore_ascii_case(sha256))
}

fn sha256_of(mut file: File) -> std::io::Result<String> {
    let mut digest = Context::new(&SHA256);
    let mut chunk = vec![0; CHUNK];
    file.seek(SeekFrom::Start(0))?;
    loop {
        match file.read(&mut chunk)? {
            0 => return Ok(hex(digest)),
            read => digest.update(&chunk[..read]),
        }
    }
}

fn hex(digest: Context) -> String {
    let digest = digest.finish();
    (digest.as_ref().iter())
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn no_connection() -> String {
    msg_str!("There is no connection, or it breaks off. The download goes on by itself as soon as it can.").into()
}

fn not_as_listed(name: &str) -> String {
    msg!("The download of {name} is not the file it should be (its size or its SHA-256 checksum is another), so it was not used.")
}

fn too_large(name: &str) -> String {
    msg!("{name} is larger than the launcher downloads.")
}

fn not_written(error: std::io::Error) -> String {
    msg!("Could not write the download: {error}")
}

#[cfg(test)]
#[path = "transfer_tests.rs"]
mod tests;
