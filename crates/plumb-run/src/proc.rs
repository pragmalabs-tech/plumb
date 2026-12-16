//! Processes, through `ps` and `kill`: this repo forbids unsafe code, and both are on every Mac
//! and Linux.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Process IDs with the time each one started. An ID alone isn't enough: after a crash or a
/// restart the same number can belong to something of the owner's.
pub type Seen = BTreeMap<u32, String>;

struct Row {
    pid: u32,
    parent: u32,
    started: String,
}

fn table() -> Vec<Row> {
    let out = Command::new("ps")
        .args(["-axo", "pid=,ppid=,stat=,lstart="])
        .env("LC_ALL", "C")
        .output();
    let text = out.map(|o| o.stdout).unwrap_or_default();
    String::from_utf8_lossy(&text)
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let pid = w.next()?.parse().ok()?;
            let parent = w.next()?.parse().ok()?;
            let zombie = w.next()?.starts_with('Z');
            let started = w.collect::<Vec<_>>().join(" ");
            (!zombie).then_some(Row {
                pid,
                parent,
                started,
            })
        })
        .collect()
}

/// When the process started, if it's running.
pub fn started(pid: u32) -> Option<String> {
    table()
        .into_iter()
        .find(|r| r.pid == pid)
        .map(|r| r.started)
}

/// Adds every process under the ones already in `seen`. Called while they run, because one
/// whose parent has ended can't be found afterwards.
pub fn follow(seen: &mut Seen) {
    let rows = table();
    loop {
        let before = seen.len();
        for r in &rows {
            let parent_is_ours = rows
                .iter()
                .any(|p| p.pid == r.parent && seen.get(&p.pid) == Some(&p.started));
            if parent_is_ours {
                seen.insert(r.pid, r.started.clone());
            }
        }
        if seen.len() == before {
            return;
        }
    }
}

fn alive(seen: &Seen) -> Vec<String> {
    table()
        .iter()
        .filter(|r| seen.get(&r.pid) == Some(&r.started))
        .map(|r| r.pid.to_string())
        .collect()
}

fn signal(how: &str, pids: &[String]) {
    let _ = Command::new("kill")
        .arg(how)
        .args(pids)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Ends every process in `seen` and all that they started: first asked, then forced.
pub fn end(seen: &mut Seen) {
    follow(seen);
    let mut left = alive(seen);
    if left.is_empty() {
        return;
    }
    signal("-TERM", &left);
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
        follow(seen);
        left = alive(seen);
        if left.is_empty() {
            return;
        }
    }
    signal("-KILL", &left);
}

pub fn save(path: &Path, seen: &Seen) {
    let text: String = seen.iter().map(|(p, s)| format!("{p} {s}\n")).collect();
    let _ = std::fs::write(path, text);
}

pub fn load(path: &Path) -> Seen {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (p, s) = l.split_once(' ')?;
            Some((p.parse().ok()?, s.to_owned()))
        })
        .collect()
}
