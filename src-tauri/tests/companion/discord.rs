// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A Discord of the test's own, on a pipe of its own: the player's is never spoken to. It takes every
//! activity, keeps what it was last shown, and passes on a Join.

use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PeekNamedPipe};

/// Discord's kind of frame that holds a command or an answer.
const FRAME: u32 = 1;
/// A frame's kind and length, four bytes each.
const HEADER: usize = 8;
const BUFFER: u32 = 65536;
/// PIPE_UNLIMITED_INSTANCES.
const ANY_NUMBER: u32 = 255;
const POLL: Duration = Duration::from_millis(20);

#[derive(Default)]
struct Now {
    /// Every activity in the order it came; null for one cleared.
    shown: Vec<Value>,
    /// A join to pass on to whoever listens for one.
    join: Option<String>,
    connections: usize,
}

pub struct Discord {
    pub pipe: String,
    now: Arc<Mutex<Now>>,
}

impl Discord {
    pub fn start() -> Self {
        let pipe = format!(r"\\.\pipe\romevi-test-discord-{}", std::process::id());
        let now = Arc::new(Mutex::new(Now::default()));
        let (name, state) = (pipe.clone(), now.clone());
        std::thread::spawn(move || loop {
            let connected = instance(&name);
            let state = state.clone();
            std::thread::spawn(move || serve(connected, &state));
        });
        Self { pipe, now }
    }

    /// Every activity it was shown.
    pub fn shown(&self) -> Vec<Value> {
        self.now.lock().unwrap().shown.clone()
    }

    /// The player presses Join on a friend's server.
    pub fn press_join(&self, secret: &str) {
        self.now.lock().unwrap().join = Some(secret.to_owned());
    }

    /// How many programs speak to it at this moment.
    pub fn connections(&self) -> usize {
        self.now.lock().unwrap().connections
    }
}

/// The next program that connects.
fn instance(name: &str) -> File {
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: a NUL-terminated name; the handle is checked and the file's from here on. A program that
    // connected before the wait is as good.
    unsafe {
        let none = std::ptr::null();
        let pipe = CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX,
            0,
            ANY_NUMBER,
            BUFFER,
            BUFFER,
            0,
            none,
        );
        assert_ne!(pipe, INVALID_HANDLE_VALUE);
        ConnectNamedPipe(pipe, std::ptr::null_mut());
        File::from_raw_handle(pipe)
    }
}

/// How many bytes wait; none once the program is gone.
fn waiting(pipe: &File) -> Option<u32> {
    let mut ready = 0;
    let none = std::ptr::null_mut();
    // SAFETY: the open pipe's handle; only the count is asked for.
    let there = unsafe {
        PeekNamedPipe(
            pipe.as_raw_handle(),
            none,
            0,
            none.cast(),
            &mut ready,
            none.cast(),
        )
    };
    (there != 0).then_some(ready)
}

fn say(pipe: &mut File, body: &Value) -> std::io::Result<()> {
    let body = body.to_string();
    let mut frame = FRAME.to_le_bytes().to_vec();
    frame.extend((body.len() as u32).to_le_bytes());
    frame.extend(body.as_bytes());
    pipe.write_all(&frame)
}

fn hear(pipe: &mut File) -> std::io::Result<Value> {
    let mut head = [0; HEADER];
    pipe.read_exact(&mut head)?;
    let length = u32::from_le_bytes(head[4..].try_into().unwrap());
    let mut body = vec![0; length as usize];
    pipe.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body)?)
}

fn serve(mut pipe: File, now: &Mutex<Now>) {
    now.lock().unwrap().connections += 1;
    let mut listens = false;
    while let Some(ready) = waiting(&pipe) {
        if ready == 0 {
            // Only one that asked to hear of joins gets one.
            let join = listens.then(|| now.lock().unwrap().join.take()).flatten();
            if let Some(secret) = join {
                let told = json!({ "cmd": "DISPATCH", "evt": "ACTIVITY_JOIN", "data": { "secret": secret } });
                if say(&mut pipe, &told).is_err() {
                    break;
                }
            }
            std::thread::sleep(POLL);
            continue;
        }
        let Ok(heard) = hear(&mut pipe) else { break };
        let answer = match heard["cmd"].as_str() {
            None => json!({ "cmd": "DISPATCH", "evt": "READY" }),
            Some(command) => {
                listens |= command == "SUBSCRIBE";
                if command == "SET_ACTIVITY" {
                    now.lock()
                        .unwrap()
                        .shown
                        .push(heard["args"]["activity"].clone());
                }
                json!({ "cmd": command, "nonce": heard["nonce"], "data": {} })
            }
        };
        if say(&mut pipe, &answer).is_err() {
            break;
        }
    }
    now.lock().unwrap().connections -= 1;
}
