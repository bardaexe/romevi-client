// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the launcher and the overlay's program say to each other on the program's standard input
//! and output: JSON, a line each (romevi-server `crates/romevi-nui/src/social/ipc.rs`, which these
//! words are the launcher's side of). A file's bytes follow its line.

use std::io::{BufRead, Read, Write};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The longest line taken from the program, in bytes: a call's arguments are at most 1 MiB.
const MAX_LINE: u64 = 4 * 1024 * 1024;

/// From the launcher to the program.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub(super) enum ToProgram {
    /// The file [`FromProgram::Read`] asked for: its `size` bytes follow. None: no such file.
    File { id: u64, size: Option<u64> },
    /// The answer to [`FromProgram::Call`]: what it gives (`ok`), or the error it ends with.
    Reply { id: u64, ok: bool, body: Value },
    /// The launcher's state changed: the page asks for what it shows again.
    Changed,
    /// The game or the launcher is closing.
    Quit,
}

/// The program's first line, from the process that starts it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub(super) enum Starting {
    /// It starts: the names the game opens its picture and its input by, and how it is held.
    Started {
        picture: String,
        input: String,
        isolation: String,
    },
    /// It cannot be started here.
    Failed { why: String },
}

/// From the program to the launcher.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub(super) enum FromProgram {
    /// It runs: once a second.
    Alive {},
    /// The page loads one of its files.
    Read { id: u64, path: String },
    /// The page calls the launcher's function `name`.
    Call { id: u64, name: String, args: Value },
    /// The player copied `text` in the overlay.
    Copy { text: String },
    /// Something worth the log.
    Log { text: String },
}

/// Writes `word` as a line, then `bytes` (a file's).
pub(super) fn write(
    output: &mut impl Write,
    word: &ToProgram,
    bytes: Option<&[u8]>,
) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(word).map_err(std::io::Error::other)?;
    line.push(b'\n');
    output.write_all(&line)?;
    output.write_all(bytes.unwrap_or_default())?;
    output.flush()
}

/// The next line as a word; None at the end of the connection.
pub(super) fn read<Word: for<'line> Deserialize<'line>>(
    input: &mut impl BufRead,
) -> std::io::Result<Option<Word>> {
    let mut line = Vec::new();
    Read::take(&mut *input, MAX_LINE).read_until(b'\n', &mut line)?;
    if line.is_empty() {
        return Ok(None);
    }
    if line.last() != Some(&b'\n') {
        return Err(std::io::Error::other("a line too long, or cut short"));
    }
    serde_json::from_slice(&line)
        .map(Some)
        .map_err(std::io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_programs_words_are_read() {
        let said = concat!(
            r#"{"t":"started","picture":"p","input":"i","isolation":"container"}"#,
            "\n",
            r#"{"t":"alive","turned_ms":3,"phase":"rest"}"#,
            "\n",
            r#"{"t":"call","id":7,"name":"snapshot","args":null}"#,
            "\n",
            r#"{"t":"read","id":8,"path":"assets/a.js"}"#,
            "\n",
        );
        let mut input = said.as_bytes();
        let started: Option<Starting> = read(&mut input).unwrap();
        assert!(matches!(started, Some(Starting::Started { .. })));
        let alive: Option<FromProgram> = read(&mut input).unwrap();
        assert_eq!(alive, Some(FromProgram::Alive {}));
        let call: Option<FromProgram> = read(&mut input).unwrap();
        let snapshot = FromProgram::Call {
            id: 7,
            name: "snapshot".into(),
            args: Value::Null,
        };
        assert_eq!(call, Some(snapshot));
        assert!(read::<FromProgram>(&mut input).unwrap().is_some());
        assert!(read::<FromProgram>(&mut input).unwrap().is_none());
        assert!(read::<FromProgram>(&mut &b"{\"t\":\"alive\""[..]).is_err());
    }

    #[test]
    fn a_file_goes_behind_its_line() {
        let mut out = Vec::new();
        let file = ToProgram::File {
            id: 8,
            size: Some(3),
        };
        write(&mut out, &file, Some(b"abc")).unwrap();
        let reply = ToProgram::Reply {
            id: 7,
            ok: true,
            body: json!([1]),
        };
        write(&mut out, &reply, None).unwrap();
        write(&mut out, &ToProgram::Changed, None).unwrap();
        let lines = [
            r#"{"t":"file","id":8,"size":3}"#,
            r#"abc{"t":"reply","id":7,"ok":true,"body":[1]}"#,
            r#"{"t":"changed"}"#,
            "",
        ];
        assert_eq!(String::from_utf8(out).unwrap(), lines.join("\n"));
    }
}
