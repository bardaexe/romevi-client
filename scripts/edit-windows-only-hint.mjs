import fs from "node:fs";
const file = "C:/dev/vilauncher/src-tauri/src/launcher.rs";
const raw = fs.readFileSync(file, "utf8");
const crlf = raw.includes("\r\n");
let text = raw.replace(/\r\n/g, "\n");

function replaceOnce(oldText, newText) {
  const n = text.split(oldText).length - 1;
  if (n !== 1) throw new Error(`expected 1 match, found ${n}: ${oldText.slice(0, 80)}`);
  text = text.replace(oldText, () => newText);
}

replaceOnce(
`    drop(j);
    let status = status?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("{:?} ended with {status}", c.get_program()))
}`,
`    drop(j);
    let status = status?;
    if status.success() {
        return Ok(());
    }
    // A build that fails because the project uses Windows-only libraries says so in the
    // log, where the player reads why it failed.
    let mut j = job.lock().unwrap();
    let recent: Vec<String> = j.log.iter().rev().take(400).cloned().collect();
    if let Some(hint) = windows_only_hint(&recent, cfg!(windows)) {
        j.log.push(hint.to_string());
    }
    drop(j);
    Err(format!("{:?} ended with {status}", c.get_program()))
}

/// The line the log gets when a build failed because the project's code uses a crate
/// that only builds for Windows (\`windows_sys\`): the games are Windows-only, so the
/// project cannot be built on this system. None on Windows, or when the log does not
/// show that error.
fn windows_only_hint(lines: &[String], windows: bool) -> Option<&'static str> {
    if windows {
        return None;
    }
    let names_windows_crate = lines.iter().any(|line| {
        line.contains("\`windows_sys\`") && (line.contains("cannot find") || line.contains("unresolved"))
    });
    names_windows_crate.then_some(
        "This project's code uses Windows-only libraries (windows_sys), so it cannot be built on this system. VIctory games are Windows-only: build and play them on Windows.",
    )
}`
);

fs.writeFileSync(file, crlf ? text.replace(/\n/g, "\r\n") : text);
console.log("launcher.rs updated");
