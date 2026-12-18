// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Answers with bytes on a [`Line`]: `DATA <n>` and its `n` bytes (a server's streamed assets,
//! online/assets.rs).

use super::{block_on, no_answer, read_failure, Failure, Line, READ_CHUNK};

impl Line {
    /// Sends `line` and reads the answer: `DATA <n>` and its `n` bytes (at most `most`). An
    /// `ERROR <code>` answer is `Err` with the code.
    pub(crate) fn exchange_data(&mut self, line: &str, most: usize) -> Result<Vec<u8>, String> {
        let head = self.exchange(line)?;
        let mut fields = head.split_whitespace();
        let length = match (fields.next(), fields.next(), fields.next()) {
            (Some("DATA"), Some(length), None) => length
                .parse::<usize>()
                .ok()
                .filter(|&length| length <= most)
                .ok_or_else(|| msg_str!("The server did not answer.").to_string())?,
            (Some("ERROR"), Some(code), None) => return Err(code.to_owned()),
            _ => return Err(msg_str!("The server did not answer.").to_string()),
        };
        let address = self.address;
        let timeout = self.timeout;
        block_on(async {
            tokio::time::timeout(timeout, self.read_bytes(length))
                .await
                .unwrap_or(Err(Failure::Said(
                    msg_str!("The server did not answer in time.").to_owned(),
                )))
        })
        .map_err(|failure| failure.message(address))
    }

    /// The next `length` bytes: those read past the last line first.
    async fn read_bytes(&mut self, length: usize) -> Result<Vec<u8>, Failure> {
        while self.buffer.len() < length {
            let mut chunk = [0u8; READ_CHUNK];
            match self.recv.read(&mut chunk).await.map_err(read_failure)? {
                Some(read) => self.buffer.extend_from_slice(&chunk[..read]),
                None => return Err(no_answer()),
            }
        }
        Ok(self.buffer.drain(..length).collect())
    }
}
