//! Reads the intent as it was at a version in git, without touching the checkout (STEER-2).

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use plumb_core::{Code, Config, Workspace};

fn git(repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| format!("git can't run: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// The text of each file at `sha`, in order, from one `git cat-file` instead of one per file.
fn contents(repo: &Path, sha: &str, names: &[String]) -> Result<Vec<String>, String> {
    let io = |e: std::io::Error| format!("git can't run: {e}");
    let mut child = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(io)?;
    let asks: String = names.iter().map(|n| format!("{sha}:./{n}\n")).collect();
    // Written from a second thread: git answers while it still reads, and both pipes are small.
    let stdin = child.stdin.take();
    let writer = std::thread::spawn(move || {
        if let Some(mut s) = stdin {
            let _ = s.write_all(asks.as_bytes());
        }
    });
    let out = child.wait_with_output().map_err(io)?;
    let _ = writer.join();

    // Each answer is `<object> blob <size>\n<bytes>\n`.
    let mut rest = out.stdout.as_slice();
    let mut texts = Vec::with_capacity(names.len());
    for name in names {
        let bad = || format!("git can't read {name}");
        let end = rest.iter().position(|b| *b == b'\n').ok_or_else(bad)?;
        let size: usize = String::from_utf8_lossy(&rest[..end])
            .rsplit(' ')
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(bad)?;
        let body = rest.get(end + 1..end + 1 + size).ok_or_else(bad)?;
        texts.push(String::from_utf8_lossy(body).into_owned());
        rest = rest.get(end + size + 2..).unwrap_or(&[]);
    }
    Ok(texts)
}

/// The workspace at `rev`: `intent.toml` and every text file under the intent folder.
pub fn workspace_at(repo: &Path, rev: &str) -> Result<Workspace, String> {
    // Resolved first, so a name that starts with a dash is never read as an option.
    let spec = format!("{rev}^{{commit}}");
    let sha = git(
        repo,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &spec,
        ],
    )
    .map_err(|_| format!("git has no version called {rev}"))?;
    let sha = String::from_utf8_lossy(&sha).trim().to_owned();

    // `./` makes every path relative to `repo`, which may be a folder inside a larger git repo.
    let toml = git(repo, &["show", &format!("{sha}:./intent.toml")]).ok();
    let toml = toml.map(|t| String::from_utf8_lossy(&t).into_owned());
    let root = toml
        .as_deref()
        .and_then(|t| Config::from_toml(t).ok())
        .unwrap_or_default()
        .root;
    let list = git(
        repo,
        &["ls-tree", "-r", "-z", "--name-only", &sha, "--", &root],
    )?;
    let names: Vec<String> = list
        .split(|b| *b == 0)
        .filter(|n| !n.is_empty())
        .map(|n| String::from_utf8_lossy(n).into_owned())
        .collect();
    if names.is_empty() {
        return Err(format!("{rev} has no {root}/ folder"));
    }
    let mut files: Vec<(String, String)> = Vec::new();
    if let Some(t) = toml {
        files.push(("intent.toml".to_owned(), t));
    }
    let names: Vec<String> = names
        .into_iter()
        .filter(|n| n.ends_with(".md") || n.ends_with(".html"))
        .collect();
    let texts = contents(repo, &sha, &names)?;
    files.extend(names.into_iter().zip(texts));
    let pairs: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let ws = Workspace::in_memory(&pairs);
    if ws.graph().issues.iter().any(|i| i.code == Code::OldLayout) {
        return Err(format!(
            "{rev} uses the old layout (why/ and what/), which is no longer read"
        ));
    }
    Ok(ws)
}
