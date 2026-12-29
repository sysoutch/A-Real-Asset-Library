//! Running other programs that do work for the app, and listening to them.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

use asset_library_core::{Error, Result};
use serde_json::Value;

/// Scripts begin a line with this if it is meant for the app.
const MARK: &str = "asset-library:";
/// How soon "stop" is heard.
const LISTEN: Duration = Duration::from_millis(100);
/// Lines to keep of what a program says, in case it ends badly.
const KEEP: usize = 400;

#[derive(Debug, PartialEq, Eq)]
pub enum End {
    Finished,
    /// It ended with an error, and this is the last that it said.
    Broken(String),
    Stopped,
}

/// Without a black window that flashes up.
pub fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Runs a program to its end. `on_word` gets each JSON value that it says to the app.
pub fn follow(program: &Path, command: &mut Command, stop: &AtomicBool, on_word: &mut dyn FnMut(&Value)) -> Result<End> {
    quiet(command).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|error| Error::file("start", program, error))?;
    let (sender, lines) = channel();
    let outputs: [Option<Box<dyn std::io::Read + Send>>; 2] =
        [child.stdout.take().map(|out| Box::new(out) as _), child.stderr.take().map(|out| Box::new(out) as _)];
    for output in outputs.into_iter().flatten() {
        let sender = sender.clone();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(output);
            let mut line = Vec::new();
            // Paths in other alphabets are not always valid text.
            while reader.read_until(b'\n', &mut line).is_ok_and(|read| read > 0) {
                if sender.send(String::from_utf8_lossy(&line).trim_end().to_string()).is_err() {
                    return;
                }
                line.clear();
            }
        });
    }
    drop(sender);
    let mut said: Vec<String> = Vec::new();
    loop {
        if stop.load(Ordering::Relaxed) {
            child.kill().ok();
            child.wait().ok();
            return Ok(End::Stopped);
        }
        match lines.recv_timeout(LISTEN) {
            Ok(line) => match line.find(MARK).and_then(|at| serde_json::from_str(&line[at + MARK.len()..]).ok()) {
                Some(word) => on_word(&word),
                None => {
                    if said.len() == KEEP {
                        said.remove(0);
                    }
                    said.push(line);
                }
            },
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let status = child.wait().map_err(|error| Error::file("run", program, error))?;
    if status.success() {
        return Ok(End::Finished);
    }
    let errors = said.iter().rev().filter(|line| line.contains("rror")).take(3);
    let mut last: Vec<_> = errors.cloned().collect();
    last.reverse();
    Ok(End::Broken(if last.is_empty() { said.last().cloned().unwrap_or_default() } else { last.join("\n") }))
}

/// Lets a script work off a list of jobs, which it finds in the file `list`. It says
/// `start`, `done` and `failed` with the number of a job. Where it breaks, that job is
/// over, and the others get another try. `false` if it was stopped.
pub fn work_off(
    program: &Path,
    command: &dyn Fn() -> Command,
    mut jobs: Vec<(usize, Value)>,
    list: &Path,
    stop: &AtomicBool,
    on_start: &mut dyn FnMut(usize),
    on_end: &mut dyn FnMut(usize, std::result::Result<&Value, String>),
) -> Result<bool> {
    while !jobs.is_empty() {
        let text = Value::from_iter(jobs.iter().map(|(_, job)| job.clone())).to_string();
        std::fs::write(list, text).map_err(|error| Error::file("write", list, error))?;
        // The job that it is at, and how many are over.
        let (mut current, mut over) = (None, 0);
        let end = follow(program, &mut command(), stop, &mut |word| {
            let number = |name: &str| word[name].as_u64().map(|at| at as usize).filter(|at| *at < jobs.len());
            if let Some(at) = number("start") {
                current = Some(at);
                on_start(jobs[at].0);
            } else if let Some(at) = number("done") {
                on_end(jobs[at].0, Ok(&jobs[at].1));
                over = at + 1;
            } else if let Some(at) = number("failed") {
                on_end(jobs[at].0, Err(word["why"].as_str().unwrap_or_default().into()));
                over = at + 1;
            }
        })?;
        let why = match end {
            End::Stopped => return Ok(false),
            // Some programs end with an error although all jobs went well.
            _ if over == jobs.len() => return Ok(true),
            End::Finished => "it closed before it was done".into(),
            End::Broken(why) if why.is_empty() => "it closed without a word".into(),
            End::Broken(why) => why,
        };
        match current {
            Some(at) if at >= over => {
                on_end(jobs[at].0, Err(why));
                jobs.drain(..=at);
            }
            Some(_) => drop(jobs.drain(..over)),
            // It did not even begin. Another try would end the same way.
            None => {
                jobs.iter().for_each(|(index, _)| on_end(*index, Err(why.clone())));
                break;
            }
        }
    }
    Ok(true)
}
