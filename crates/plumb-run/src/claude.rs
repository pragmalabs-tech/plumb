//! One call of the Claude Code CLI (DEC-CLAUDE-CLI): what it's given, what it does, how it ends.

use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::agent::Agent;
use crate::proc::{self, Seen};

pub struct Ask<'a> {
    pub agent: &'a Agent,
    /// Where it works. Its file tools and its commands can't write anywhere else.
    pub cwd: &'a Path,
    pub prompt: &'a str,
    /// The shape of its last word.
    pub answer: Value,
    /// The session to go on with.
    pub resume: Option<&'a str>,
    /// Where the run keeps its logs and the list of its processes.
    pub dir: &'a Path,
    pub seconds: u64,
}

pub enum News {
    Session(String),
    Step(String),
}

pub enum End {
    Answer(Value),
    TimeUp,
    /// The plan's usage limit, with the time it resets if Claude Code says so.
    Limit(Option<u64>),
    Broke(String),
}

impl Ask<'_> {
    /// Only the agent's own tools are offered, only project settings are read (the owner's own
    /// plugins could add tools), and commands run in Claude Code's sandbox with no way out.
    fn args(&self) -> Vec<String> {
        let a = self.agent;
        let edits = |t: &String| matches!(t.as_str(), "Edit" | "Write" | "NotebookEdit");
        let reads = |t: &String| matches!(t.as_str(), "Read" | "Glob" | "Grep" | "LSP");
        let mode = if a.tools.iter().any(edits) {
            "acceptEdits"
        } else {
            "dontAsk"
        };
        let sandbox = json!({"sandbox": {
            "enabled": true,
            "failIfUnavailable": true,
            "autoAllowBashIfSandboxed": true,
            "allowUnsandboxedCommands": false,
            "filesystem": {"allowWrite": a.writes},
        }});
        let mut v: Vec<String> = [
            "-p",
            "--output-format",
            "stream-json",
            "--verbose",
            "--setting-sources",
            "project",
            "--strict-mcp-config",
            "--no-chrome",
            "--permission-prompts",
            "none",
            "--permission-mode",
            mode,
            "--tools",
            &a.tools.join(","),
            "--settings",
            &sandbox.to_string(),
            "--json-schema",
            &self.answer.to_string(),
        ]
        .map(str::to_owned)
        .into();
        // Reading and editing inside the folder need no permission; outside it they get none.
        let allow: Vec<&str> = a
            .tools
            .iter()
            .filter(|t| !edits(t) && !reads(t))
            .map(String::as_str)
            .collect();
        for (flag, value) in [
            ("--allowedTools", Some(allow.join(","))),
            ("--model", a.model.clone()),
            ("--resume", self.resume.map(str::to_owned)),
        ] {
            if let Some(value) = value.filter(|v| !v.is_empty()) {
                v.extend([flag.to_owned(), value]);
            }
        }
        v
    }

    pub fn run(&self, news: &mut dyn FnMut(News)) -> End {
        match self.try_run(news) {
            Ok(end) => end,
            Err(e) => End::Broke(format!("claude can't run: {e}")),
        }
    }

    fn try_run(&self, news: &mut dyn FnMut(News)) -> std::io::Result<End> {
        let log = |name: &str| {
            File::options()
                .create(true)
                .append(true)
                .open(self.dir.join(name))
        };
        let mut events = log("claude.jsonl")?;
        let errors = self.dir.join("claude.err");
        let mut cmd = Command::new("claude");
        cmd.args(self.args())
            .current_dir(self.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(File::create(&errors)?);
        // Started from inside Claude Code, a run is still its own session.
        for k in [
            "CLAUDECODE",
            "CLAUDE_CODE_ENTRYPOINT",
            "CLAUDE_CODE_SESSION_ID",
            "CLAUDE_CODE_CHILD_SESSION",
            "CLAUDE_CODE_SESSION_ATTENDED",
            "CLAUDE_CODE_MESSAGING_SOCKET",
            "CLAUDE_CODE_MESSAGING_TOKEN",
            "CLAUDE_PID",
            "CLAUDE_EFFORT",
        ] {
            cmd.env_remove(k);
        }
        let mut child = cmd.spawn()?;
        let mut seen: Seen = proc::started(child.id())
            .map(|s| (child.id(), s))
            .into_iter()
            .collect();
        let pids = self.dir.join("pids");
        proc::save(&pids, &seen);

        if let Some(mut stdin) = child.stdin.take() {
            let prompt = self.prompt.to_owned();
            std::thread::spawn(move || stdin.write_all(prompt.as_bytes()));
        }
        let (tx, rx) = channel::<String>();
        if let Some(out) = child.stdout.take() {
            std::thread::spawn(move || {
                let mut out = BufReader::new(out);
                let mut line = Vec::new();
                // Bytes, not `lines()`: one bad character must not end the stream.
                while out.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                    if tx
                        .send(String::from_utf8_lossy(&line).into_owned())
                        .is_err()
                    {
                        return;
                    }
                    line.clear();
                }
            });
        }

        // `Instant` stands still while the Mac sleeps, so a closed lid doesn't use up the time.
        let began = Instant::now();
        let mut looked = began;
        let mut heard = Heard::default();
        let mut gone = None;
        let end = loop {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(line) => {
                    let _ = events.write_all(line.as_bytes());
                    if let Some(end) = heard.line(&line, self, news) {
                        break Some(end);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break None,
                // Something it started can hold the pipe open after it has gone.
                Err(RecvTimeoutError::Timeout) => {
                    if gone.is_none() && child.try_wait()?.is_some() {
                        gone = Some(Instant::now());
                    }
                    if gone.is_some_and(|g| g.elapsed() > Duration::from_secs(2)) {
                        break None;
                    }
                }
            }
            if began.elapsed() >= Duration::from_secs(self.seconds) {
                break Some(End::TimeUp);
            }
            if looked.elapsed() > Duration::from_secs(1) {
                proc::follow(&mut seen);
                proc::save(&pids, &seen);
                looked = Instant::now();
            }
        };
        // A server or a watcher it left behind ends with it.
        proc::end(&mut seen);
        let status = child.wait()?;
        Ok(end.unwrap_or_else(|| {
            let err = std::fs::read_to_string(&errors).unwrap_or_default();
            let last = err.trim().lines().last().unwrap_or("").to_owned();
            heard.end(&if last.is_empty() {
                format!("claude ended early ({status})")
            } else {
                last
            })
        }))
    }
}

/// What has been heard so far that decides how it ended.
#[derive(Default)]
struct Heard {
    answer: Option<Value>,
    limit: Option<Option<u64>>,
    error: Option<String>,
}

impl Heard {
    /// Gives an end only when it must be ended now.
    fn line(&mut self, line: &str, ask: &Ask, news: &mut dyn FnMut(News)) -> Option<End> {
        let v: Value = serde_json::from_str(line).ok()?;
        match (v["type"].as_str()?, v["subtype"].as_str()) {
            ("system", Some("init")) => {
                // Proof that a tool that is off is off, from Claude Code itself (RUN-7).
                let extra = v["tools"].as_array().into_iter().flatten().find(|t| {
                    t.as_str().is_some_and(|t| {
                        t != "StructuredOutput" && !ask.agent.tools.iter().any(|x| x == t)
                    })
                });
                if let Some(t) = extra.and_then(Value::as_str) {
                    let who = &ask.agent.job;
                    return Some(End::Broke(format!(
                        "Claude Code gave the {who} {t}, which is off"
                    )));
                }
                if let Some(s) = v["session_id"].as_str() {
                    news(News::Session(s.to_owned()));
                }
            }
            ("assistant", _) => {
                for c in v["message"]["content"].as_array().into_iter().flatten() {
                    if c["type"] == "tool_use" && c["name"] != "StructuredOutput" {
                        news(News::Step(step(c, ask.cwd)));
                    }
                }
            }
            ("rate_limit_event", _) => {
                let i = &v["rate_limit_info"];
                self.limit = (i["status"] == "rejected").then(|| i["resetsAt"].as_u64());
            }
            ("result", _) => {
                let said = v["result"].as_str().unwrap_or("").trim();
                if v["is_error"] == true {
                    self.error = Some(said.lines().next().unwrap_or("").to_owned());
                } else {
                    self.answer = v
                        .get("structured_output")
                        .filter(|o| o.is_object())
                        .cloned();
                    self.error = Some("claude ended without saying whether it was done".into());
                }
            }
            _ => {}
        }
        None
    }

    fn end(self, otherwise: &str) -> End {
        match self {
            Heard {
                answer: Some(a), ..
            } => End::Answer(a),
            Heard {
                limit: Some(at), ..
            } => End::Limit(at),
            Heard { error, .. } => End::Broke(
                error
                    .filter(|e| !e.is_empty())
                    .unwrap_or(otherwise.to_owned()),
            ),
        }
    }
}

/// One line for a tool call: its name and the file, command or pattern it's about.
fn step(call: &Value, cwd: &Path) -> String {
    let name = call["name"].as_str().unwrap_or("");
    let about = [
        "file_path",
        "notebook_path",
        "description",
        "command",
        "pattern",
        "url",
        "query",
    ]
    .into_iter()
    .find_map(|k| call["input"][k].as_str())
    .unwrap_or("");
    let cwd = format!("{}/", cwd.display());
    let line = about.lines().next().unwrap_or("").replace(&cwd, "");
    format!("{name} {line}").trim().chars().take(90).collect()
}
