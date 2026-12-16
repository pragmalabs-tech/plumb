//! Every use of git: reading the intent at a version (STEER-2), and each build's own copy of
//! the repo (RUN-2).

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use plumb_core::{Code, Config, Workspace};

/// Runs git and gives its output without the last line end.
pub fn text(repo: &Path, args: &[&str]) -> Result<String, String> {
    git(repo, args).map(|o| String::from_utf8_lossy(&o).trim_end().to_owned())
}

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
        // A merge conflict is told on stdout, everything else on stderr.
        let said = [out.stderr, out.stdout].concat();
        Err(String::from_utf8_lossy(&said).trim().to_owned())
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

/// The branch that builds start from and Accept merges into.
pub fn main_branch(repo: &Path) -> Result<&'static str, String> {
    ["main", "master"]
        .into_iter()
        .find(|b| {
            let name = format!("refs/heads/{b}");
            git(repo, &["show-ref", "--verify", "--quiet", &name]).is_ok()
        })
        .ok_or_else(|| "this repo has no main branch".to_owned())
}

pub fn sha(repo: &Path, rev: &str) -> Result<String, String> {
    text(
        repo,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{rev}^{{commit}}"),
        ],
    )
}

/// A clone rather than a worktree: a worktree shares its branches and its stash with the
/// owner's checkout, so a careless command in it could move `main`. The clone has no remote,
/// so nothing in it can push.
pub fn copy(repo: &Path, branch: &str, to: &Path) -> Result<(), String> {
    let (from, dest) = (repo.display().to_string(), to.display().to_string());
    git(
        repo,
        &["clone", "-q", "--local", "--branch", branch, &from, &dest],
    )?;
    git(to, &["remote", "remove", "origin"])?;
    for key in ["user.name", "user.email"] {
        if let Ok(v) = text(repo, &["config", key]) {
            git(to, &["config", key, &v])?;
        }
    }
    Ok(())
}

/// Puts the copy's branch into the owner's repo. Only the branch: no file of the checkout, and
/// nothing is checked out.
pub fn publish(repo: &Path, copy: &Path, branch: &str) -> Result<(), String> {
    let both = format!("+refs/heads/{branch}:refs/heads/{branch}");
    let from = copy.display().to_string();
    git(
        repo,
        &[
            "fetch",
            "-q",
            "--no-tags",
            "--no-write-fetch-head",
            &from,
            &both,
        ],
    )
    .map(drop)
}

/// Brings the owner's `main` into the copy's branch, and gives the commit it was at.
pub fn take_main(repo: &Path, copy: &Path, main: &str) -> Result<String, String> {
    let from = repo.display().to_string();
    let r = format!("refs/heads/{main}");
    git(copy, &["fetch", "-q", "--no-tags", &from, &r])?;
    let at = sha(copy, "FETCH_HEAD")?;
    if let Err(e) = git(copy, &["merge", "-q", "--no-edit", &at]) {
        let _ = git(copy, &["merge", "--abort"]);
        return Err(format!("{main} can't be brought into the build: {e}"));
    }
    Ok(at)
}

/// The files and the change of a branch with nothing about how they came to be: no commits, no
/// messages (VERIFY-2).
pub fn export(copy: &Path, base: &str, to: &Path) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(to);
    let repo = to.join("repo");
    let io = |e: std::io::Error| format!("{}: {e}", to.display());
    std::fs::create_dir_all(&repo).map_err(io)?;
    unpack(copy, &["HEAD"], &repo)?;
    std::fs::write(to.join("change.diff"), git(copy, &["diff", base, "HEAD"])?).map_err(io)
}

/// Puts the files of a commit in a folder, or only those under the paths after it.
pub fn unpack(repo: &Path, what: &[&str], to: &Path) -> Result<(), String> {
    let io = |e: std::io::Error| format!("{}: {e}", to.display());
    let tar = to.join(".plumb.tar");
    let (tar_s, to_s) = (tar.display().to_string(), to.display().to_string());
    git(
        repo,
        &[&["archive", "--format=tar", "-o", &tar_s], what].concat(),
    )?;
    let done = Command::new("tar")
        .args(["-xf", &tar_s, "-C", &to_s])
        .status();
    if !done.map_err(io)?.success() {
        return Err("the files can't be unpacked for the Validator".into());
    }
    std::fs::remove_file(&tar).map_err(io)
}

/// Every file with changes that aren't committed, new ones included.
pub fn changed(repo: &Path) -> Result<Vec<String>, String> {
    let out = git(
        repo,
        &["status", "--porcelain", "-z", "--no-renames", "-uall"],
    )?;
    Ok(out
        .split(|b| *b == 0)
        .filter_map(|e| e.get(3..))
        .map(|f| String::from_utf8_lossy(f).into_owned())
        .collect())
}

/// Every file that isn't as it was at `from`, committed or not, new and deleted ones included.
pub fn since(copy: &Path, from: &str) -> Result<Vec<String>, String> {
    git(copy, &["add", "-A"])?;
    let args = [
        "diff",
        "--cached",
        "--name-only",
        "-z",
        "--no-renames",
        from,
    ];
    let names = git(copy, &args)?;
    let names = names.split(|b| *b == 0).filter(|n| !n.is_empty());
    Ok(names
        .map(|n| String::from_utf8_lossy(n).into_owned())
        .collect())
}

/// Puts one file back as it was at `from`, or takes it away when it wasn't there.
pub fn put_back(copy: &Path, from: &str, file: &str) -> Result<(), String> {
    let was = format!("{from}:{file}");
    if git(copy, &["cat-file", "-e", &was]).is_ok() {
        return git(copy, &["checkout", "-q", from, "--", file]).map(drop);
    }
    git(copy, &["rm", "-q", "-f", "--", file]).map(drop)
}

/// Undoes what running the checks left in the files, so the Builder doesn't commit it.
pub fn clean(copy: &Path) -> Result<(), String> {
    git(copy, &["reset", "-q", "--hard"])?;
    git(copy, &["clean", "-fdq"]).map(drop)
}

/// Commits whatever is left in the copy, if anything is.
pub fn commit_rest(copy: &Path, message: &str) -> Result<(), String> {
    if text(copy, &["status", "--porcelain"])?.is_empty() {
        return Ok(());
    }
    git(copy, &["add", "-A"])?;
    git(copy, &["commit", "-q", "-m", message]).map(drop)
}
