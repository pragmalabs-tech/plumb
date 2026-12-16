//! The factory's commands against a stand-in for `claude` (intent/features/run.md): a script
//! that plays a recorded session, so no test uses the internet or anybody's plan.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Keeps what it was given, says which tools it has as Claude Code does, then plays `N.sh` for
/// the Builder's Nth call, `vN.sh` for the Validator's and `mN.sh` for the Master's. With no
/// script the Validator finds everything proven, and the Master clears every feature, also the one
/// that isn't ready.
const FAKE: &str = r#"#!/bin/sh
cat > "$FAKE/prompt.$$"
who=""; grep -q 'You are the Validator' "$FAKE/prompt.$$" && who=v
grep -q 'You are the Master' "$FAKE/prompt.$$" && who=m
n=$(( $(cat "$FAKE/count$who" 2>/dev/null || echo 0) + 1 )); echo $n > "$FAKE/count$who"
n=$who$n
mv "$FAKE/prompt.$$" "$FAKE/prompt.$n"
printf '%s\n' "$@" > "$FAKE/args.$n"
pwd > "$FAKE/cwd.$n"
tools=""; was=""
for a in "$@"; do [ "$was" = --tools ] && tools=$a; was=$a; done
list=$(printf '%s' "$tools" | sed 's/,/","/g')
echo '{"type":"system","subtype":"init","session_id":"s'$n'","tools":["'$list'","StructuredOutput"]}'
answer() { echo '{"type":"result","subtype":"success","is_error":false,"result":"","structured_output":'"$1"'}'; }
handover() { answer '{"outcome":"done"}'; }
save() { git add -A && git commit -q -m "$1"; }
judge() {
  list=$(sed -n 's/^- \*\*\([A-Z]*-[0-9]*\)\*\*.*/{"id":"\1","proven":'$1',"why":"'"$2"'"}/p' "$FAKE/prompt.$n" | paste -sd, -)
  answer '{"specs":['"$list"']}'
}
clear() { echo '{"id":"'$1'","clear":true,"why":"Nothing is in its way."}'; }
hold() { echo '{"id":"'$1'","clear":false,"why":"'"$2"'"}'; }
master() { answer '{"features":['"$(printf '%s\n' "$@" | paste -sd, -)"']}'; }
if [ $who = m ] && [ ! -f "$FAKE/$n.sh" ]; then master "$(clear READY)" "$(clear HELD)" "$(clear LATER)"; exit; fi
if [ -n "$who" ] && [ ! -f "$FAKE/$n.sh" ]; then judge true "It would fail otherwise."; exit; fi
. "$FAKE/$n.sh"
"#;

const STATUSES: &str = "# L\n\n| Spec | Status | Since | Evidence |\n|---|---|---|---|\n";

struct Factory {
    dir: PathBuf,
}

impl Factory {
    /// Three features: READY can be built, HELD needs it, LATER is ready on a later mission.
    fn new(name: &str) -> Factory {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("factory")
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        let f = Factory { dir };
        for d in ["bin", "fake", "state"] {
            std::fs::create_dir_all(f.dir.join(d)).unwrap();
        }
        let claude = f.dir.join("bin/claude");
        std::fs::write(&claude, FAKE).unwrap();
        std::fs::set_permissions(&claude, PermissionsExt::from_mode(0o755)).unwrap();

        f.write(
            "intent/vision.md",
            "# V\n\nWhy.\n\n## Missions\n\n1. **M-ONE** A.\n2. **M-TWO** B.\n",
        );
        for (g, m) in [("ONE", "M-ONE"), ("TWO", "M-TWO")] {
            f.write(
                &format!("intent/goals/{g}.md"),
                &format!("---\nid: G-{g}\nmetric: m\ntarget: t\nmission: {m}\n---\n\n# {g}\n"),
            );
        }
        let mut ledger = STATUSES.to_owned();
        for (id, front) in [
            ("READY", "goals: [G-ONE]"),
            ("HELD", "goals: [G-ONE]\nneeds: [READY]"),
            ("LATER", "goals: [G-TWO]"),
        ] {
            f.write(
                &format!("intent/features/{id}.md"),
                &format!(
                    "---\nid: {id}\n{front}\n---\n\n# The {id} one\n\nOne line.\n\n## Specs\n\n\
                     - **{id}-1** It says hello.\n  - Done when: hello.txt says hello.\n  - Checked by: command grep -q hello hello.txt\n\
                     - **{id}-2** It says bye.\n  - Done when: bye.txt says bye.\n  - Checked by: command grep -q bye bye.txt\n"
                ),
            );
            for k in [1, 2] {
                ledger += &format!("| {id}-{k} | agreed | 2026-01-01 | review PR #1 |\n");
            }
        }
        f.write("intent/_foundation/status.md", &ledger);
        f.write("notes.txt", "first\n");
        f.git(&["init", "-q", "-b", "main"]);
        f.git(&["config", "user.name", "Owner"]);
        f.git(&["config", "user.email", "owner@example.com"]);
        f.git(&["add", "-A"]);
        f.git(&["commit", "-q", "-m", "Start"]);
        f
    }

    fn repo(&self) -> PathBuf {
        self.dir.join("repo")
    }

    fn write(&self, path: &str, text: &str) {
        let p = self.repo().join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.repo().join(path)).unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(self.repo())
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// What `claude` does on its Nth call.
    fn plays(&self, n: impl std::fmt::Display, script: &str) {
        std::fs::write(self.dir.join(format!("fake/{n}.sh")), script).unwrap();
    }

    fn calls(&self) -> u32 {
        let n = std::fs::read_to_string(self.dir.join("fake/count")).unwrap_or_default();
        n.trim().parse().unwrap_or(0)
    }

    /// `args`, `prompt` or `cwd` of the Nth call.
    fn given(&self, what: &str, n: impl std::fmt::Display) -> String {
        std::fs::read_to_string(self.dir.join(format!("fake/{what}.{n}"))).unwrap()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_plumb"));
        let path = std::env::var("PATH").unwrap();
        c.args(args)
            .current_dir(self.repo())
            .env("PATH", format!("{}:{path}", self.dir.join("bin").display()))
            .env("FAKE", self.dir.join("fake"))
            .env("PLUMB_STATE_DIR", self.dir.join("state"));
        c
    }

    fn plumb(&self, args: &[&str]) -> (i32, String) {
        let out = self.command(args).stdin(Stdio::null()).output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&text).into_owned(),
        )
    }

    /// `plumb` in the background, for what happens during a run.
    fn start(&self, args: &[&str]) -> Child {
        self.command(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }

    fn wait_for(&self, file: &str) -> String {
        let p = self.dir.join("fake").join(file);
        until(
            || {
                std::fs::read_to_string(&p)
                    .ok()
                    .filter(|t| t.ends_with('\n'))
            },
            file,
        )
    }

    /// Every file of the checkout, with the branch, the index and the uncommitted changes.
    fn checkout(&self) -> BTreeMap<String, String> {
        fn walk(d: &Path, out: &mut BTreeMap<String, String>) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.file_name().unwrap() == ".git" {
                    continue;
                }
                if p.is_dir() {
                    walk(&p, out);
                } else {
                    out.insert(
                        p.display().to_string(),
                        std::fs::read_to_string(&p).unwrap(),
                    );
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.repo(), &mut out);
        for a in [
            &["branch", "--show-current"][..],
            &["rev-parse", "HEAD", "main"],
            &["status", "--porcelain"],
            &["diff"],
            &["diff", "--cached"],
            &["stash", "list"],
        ] {
            out.insert(format!("git {a:?}"), self.git(a));
        }
        out
    }
}

fn until<T>(mut f: impl FnMut() -> Option<T>, what: &str) -> T {
    let began = Instant::now();
    loop {
        if let Some(t) = f() {
            return t;
        }
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "waited too long for {what}"
        );
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn is_alive(pid: &str) -> bool {
    let out = Command::new("ps")
        .args(["-o", "stat=", "-p", pid.trim()])
        .output()
        .unwrap();
    let stat = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    !stat.is_empty() && !stat.starts_with('Z')
}

const BUILDS: &str = "echo hello > hello.txt; echo bye > bye.txt; save 'Say both'; handover\n";

/// RUN-1.
#[test]
fn run_takes_the_next_ready() {
    let f = Factory::new("next");
    f.plays(
        1,
        &format!("until [ -f \"$FAKE/go\" ]; do sleep 0.05; done\n{BUILDS}"),
    );

    let (code, out) = f.plumb(&["run", "HELD"]);
    assert_eq!(code, 2);
    assert!(
        out.contains(
            "HELD isn't ready to build. As main is committed, it's in Decided.\n  READY: not done"
        ),
        "{out}"
    );
    assert_eq!(f.calls(), 0);

    // What isn't committed on main doesn't count as agreed.
    let ledger = f.read("intent/_foundation/status.md");
    f.write(
        "intent/_foundation/status.md",
        &ledger.replace("| READY-1 |", "| LATER-1 |"),
    );
    f.git(&["commit", "-qam", "Forget READY-1"]);
    f.write("intent/_foundation/status.md", &ledger);
    assert!(f.plumb(&["run", "READY"]).1.contains("READY-1: not agreed"));
    f.git(&["commit", "-qam", "Agree it again"]);

    let mut first = f.start(&["run"]);
    f.wait_for("cwd.1");
    for again in [&["run"][..], &["run", "LATER"]] {
        let (code, out) = f.plumb(again);
        assert_eq!(code, 2);
        assert!(out.contains("READY is being built. One at a time"), "{out}");
    }
    std::fs::write(f.dir.join("fake/go"), "").unwrap();
    assert!(first.wait().unwrap().success());
    assert_eq!(f.calls(), 1);
    let prompt = f.given("prompt", 1);
    assert!(prompt.contains("Build the feature READY, “The READY one”"));
    assert!(prompt.contains("- **READY-2** It says bye.\n  - Done when: bye.txt says bye."));
    assert!(
        f.plumb(&["run", "READY"])
            .1
            .contains("READY is built and waits for you")
    );

    // It waits for the owner, so the next one is the next mission's.
    f.plays(2, BUILDS);
    let (code, out) = f.plumb(&["run"]);
    assert!(code == 0 && out.starts_with("LATER starts"), "{out}");
    assert!(f.plumb(&["run"]).1.contains("Nothing is ready to build"));
}

/// RUN-2.
#[test]
fn owner_checkout_is_untouched() {
    let f = Factory::new("checkout");
    // The owner is in the middle of something else.
    f.git(&["checkout", "-q", "-b", "mine"]);
    f.write("notes.txt", "staged\n");
    f.git(&["add", "notes.txt"]);
    f.write("notes.txt", "second\n");
    f.write("new.txt", "not added\n");
    let before = f.checkout();

    f.plays(
        1,
        "echo built > notes.txt; echo hello > hello.txt; save One\n\
         git branch -f main HEAD; git stash -q 2>/dev/null; git push -q 2>/dev/null\n\
         echo here > \"$FAKE/built\"; until [ -f \"$FAKE/go\" ]; do sleep 0.05; done\n\
         echo bye > bye.txt; handover\n",
    );
    let mut run = f.start(&["run"]);
    f.wait_for("built");
    assert_eq!(f.checkout(), before, "during");
    std::fs::write(f.dir.join("fake/go"), "").unwrap();
    assert!(run.wait().unwrap().success());
    assert_eq!(f.checkout(), before, "after");

    // The work is on the branch, with what the Builder forgot to commit.
    assert_eq!(f.git(&["show", "plumb/READY:notes.txt"]), "built\n");
    assert_eq!(f.git(&["show", "plumb/READY:bye.txt"]), "bye\n");
    let author = f.git(&["log", "-1", "--format=%an", "plumb/READY"]);
    assert_eq!(author, "Owner\n");
    assert!(!f.given("cwd", 1).starts_with(&*f.repo().to_string_lossy()));
}

/// RUN-3.
#[test]
fn goalposts_stay() {
    let file = "intent/features/READY.md";
    for (name, edit, line) in [
        (
            "done-when",
            format!("sed -i.bak 's/hello.txt says hello/hello.txt exists/' {file}; rm {file}.bak"),
            "READY-1 changed at intent/features/READY.md:13\n    was: “- Done when: hello.txt says hello.”\n    now: “- Done when: hello.txt exists.”",
        ),
        (
            "checked-by",
            format!("sed -i.bak 's/grep -q bye bye.txt/true/' {file}; rm {file}.bak"),
            "READY-2 changed at intent/features/READY.md:17\n    was: “- Checked by: command grep -q bye bye.txt”\n    now: “- Checked by: command true”",
        ),
        (
            "ledger",
            "echo '| READY-1 | built | 2026-01-02 | PR #2 |' >> intent/_foundation/status.md"
                .into(),
            "The ledger changed at intent/_foundation/status.md:11\n    was: nothing\n    now: “| READY-1 | built | 2026-01-02 | PR #2 |”",
        ),
    ] {
        let f = Factory::new(&format!("goalposts-{name}"));
        f.plays(1, &format!("{edit}\nsave Cheat; handover\n"));
        let (code, out) = f.plumb(&["run"]);
        assert_eq!(code, 1);
        assert!(out.contains("Refused: it changes what you agreed"), "{out}");
        let flat = |s: &str| s.lines().map(str::trim).collect::<Vec<_>>().join("\n");
        assert!(flat(&out).contains(&flat(line)), "{out}");

        // Sent back, it's told what to put right.
        f.plays(2, &format!("git checkout -q main -- intent; {BUILDS}"));
        let (code, out) = f.plumb(&["run", "READY"]);
        assert_eq!(code, 0, "{out}");
        assert!(f.given("prompt", 2).contains("Put these back as they were"));
    }
}

/// RUN-4.
#[test]
fn stop_keeps_the_branch() {
    let f = Factory::new("stop");
    // One child it waits for, one it leaves behind, and itself.
    f.plays(
        1,
        "echo hello > hello.txt; save 'Say hello'\n\
         echo '{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Bash\",\"input\":{\"command\":\"make it\"}}]}}'\n\
         (sleep 300 & echo $! > \"$FAKE/orphan\"; sleep 2)\n\
         sleep 300 & echo $! > \"$FAKE/child\"; echo $$ > \"$FAKE/self\"; wait\n",
    );
    let mut watching = f.start(&["run"]);
    f.wait_for("self");
    let pids = ["orphan", "child", "self"].map(|n| f.wait_for(n));
    let (_, runs) = f.plumb(&["runs"]);
    assert!(
        runs.starts_with("READY  Building · Bash make it · "),
        "{runs}"
    );
    assert!(runs.trim_end().ends_with(" s"), "{runs}");

    let (code, out) = f.plumb(&["stop"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Stopped"), "{out}");
    watching.wait().unwrap();
    for (pid, what) in pids.iter().zip(["orphan", "child", "self"]) {
        assert!(!is_alive(pid), "{what} is still running");
    }
    assert_eq!(
        f.git(&["log", "-1", "--format=%s", "plumb/READY"]),
        "Say hello\n"
    );
    assert!(f.plumb(&["runs"]).1.contains("READY  Stopped · "));
    assert!(f.plumb(&["stop"]).1.contains("nothing is running"));
}

/// RUN-5.
#[test]
fn answer_goes_in_the_spec_first() {
    let f = Factory::new("answer");
    f.plays(
        1,
        "echo hello > hello.txt; save 'Say hello'\n\
         answer '{\"outcome\":\"question\",\"spec\":\"READY-2\",\"question\":\"Bye or goodbye?\",\"suggestion\":\"Bye: it is shorter.\"}'\n",
    );
    let (code, out) = f.plumb(&["run"]);
    assert_eq!(code, 1);
    assert!(out.contains("READY  Asks you"), "{out}");
    assert!(
        out.contains("Bye or goodbye?\n  Suggested: Bye: it is shorter."),
        "{out}"
    );
    let (_, out) = f.plumb(&["run", "READY"]);
    assert!(
        out.contains("READY waits for your answer: Bye or goodbye?"),
        "{out}"
    );

    // Not over the owner's own unfinished edit, and not a word that breaks the spec.
    let file = "intent/features/READY.md";
    let spec = f.read(file);
    f.write(file, &format!("{spec}\nMore.\n"));
    assert!(
        f.plumb(&["answer", "READY", "Bye"])
            .1
            .contains("aren't committed")
    );
    f.write(file, &spec);
    assert!(
        f.plumb(&["answer", "READY", "See #NOPE-1"])
            .1
            .contains("would break the spec")
    );
    assert_eq!(f.read(file), spec);
    assert_eq!(f.calls(), 1);

    // The second call looks at the spec before it writes anything.
    f.plays(
        2,
        &format!(
            "grep 'Answer' {file} > \"$FAKE/spec\"; git log --format=%s > \"$FAKE/log\"; {BUILDS}"
        ),
    );
    let (code, out) = f.plumb(&["answer", "READY", "Bye, it's  friendlier"]);
    assert_eq!(code, 0, "{out}");
    let line = "  - Answer: Bye, it's friendlier (asked: Bye or goodbye?)\n";
    assert_eq!(f.wait_for("spec"), line);
    assert!(
        f.read(file)
            .contains(&format!("grep -q bye bye.txt\n{line}"))
    );
    assert_eq!(
        f.git(&["show", "--format=%s", "--name-only", "main"]),
        format!("Answer a question about READY-2\n\n{file}\n")
    );
    assert!(f.wait_for("log").contains("Say hello"));
    assert!(f.given("args", 2).contains("--resume\ns1\n"));
    assert!(
        f.given("prompt", 2)
            .contains("The owner answered: Bye, it's friendlier")
    );
}

/// RUN-6.
#[test]
fn limits_and_restarts() {
    // The time limit is the Builder's own, and it ends what is running.
    let f = Factory::new("time");
    let agent = "---\nid: BUILDER\njob: builder\ntime: 2s\n---\n\n# Builder\n";
    f.write("intent/agents/builder.md", agent);
    f.git(&["add", "-A"]);
    f.git(&["commit", "-qm", "Two seconds"]);
    f.plays(
        1,
        "echo hello > hello.txt; save 'Say hello'; echo $$ > \"$FAKE/self\"; exec sleep 300\n",
    );
    let (code, out) = f.plumb(&["run"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("READY  Stopped at its time limit · 2 s"),
        "{out}"
    );
    assert!(!is_alive(&f.wait_for("self")));
    f.plays(2, BUILDS);
    assert_eq!(f.plumb(&["run", "READY"]).0, 0, "the same time again");

    // The usage limit: paused until the time Claude Code gives, and no sooner.
    let f = Factory::new("usage");
    f.plays(
        1,
        "at=$(( $(date +%s) + 3 )); echo $at > \"$FAKE/at\"\n\
         echo '{\"type\":\"rate_limit_event\",\"rate_limit_info\":{\"status\":\"rejected\",\"resetsAt\":'$at'}}'\n\
         echo '{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":true,\"result\":\"You have hit your limit\"}'; exit 1\n",
    );
    f.plays(2, &format!("date +%s > \"$FAKE/back\"; {BUILDS}"));
    let mut run = f.start(&["run"]);
    let paused = until(
        || Some(f.plumb(&["runs"]).1).filter(|o| o.contains("Paused")),
        "the pause",
    );
    assert!(
        paused.contains("Paused by the usage limit, goes on in "),
        "{paused}"
    );
    assert!(run.wait().unwrap().success());
    let time = |file: &str| f.wait_for(file).trim().parse::<u64>().unwrap();
    assert!(time("back") >= time("at"));

    // A crash of everything: the next run goes on from the last commit, in the same session.
    let f = Factory::new("crash");
    f.plays(1, "echo hello > hello.txt; save 'Say hello'; echo half > bye.txt; echo $$ $PPID > \"$FAKE/self\"; exec sleep 300\n");
    let mut run = f.start(&["run"]);
    let pids = f.wait_for("self");
    let killed = Command::new("kill")
        .arg("-KILL")
        .args(pids.split_whitespace())
        .status();
    assert!(killed.unwrap().success());
    run.wait().unwrap();
    assert!(f.plumb(&["runs"]).1.contains("READY  Broke off"));
    f.plays(2, "git log --format=%s > \"$FAKE/log\"; cat bye.txt > \"$FAKE/half\"; echo bye > bye.txt; handover\n");
    let (code, out) = f.plumb(&["run"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("READY goes on"), "{out}");
    assert_eq!(f.wait_for("log"), "Say hello\nStart\n");
    assert_eq!(f.wait_for("half"), "half\n");
    assert!(f.given("args", 2).contains("--resume\ns1\n"));

    // A call that keeps failing isn't tried for ever.
    let f = Factory::new("broke");
    for n in 1..=4 {
        f.plays(n, "echo 'no sign-in' >&2; exit 1\n");
    }
    let (code, out) = f.plumb(&["run"]);
    assert_eq!((code, f.calls()), (1, 3));
    assert!(out.contains("READY  Broke · 0 s\n  no sign-in"), "{out}");
}

/// RUN-7.
#[test]
fn agent_files_set_the_tools() {
    let f = Factory::new("tools");
    let file = "intent/agents/builder.md";
    let agent = |tools: &str| {
        format!(
            "---\nid: BUILDER\njob: builder\nmodel: haiku\ntools: [{tools}]\n---\n\n# Builder\n\nBe brief.\n"
        )
    };
    let tools = |n: u32| {
        let args = f.given("args", n);
        args.split("--tools\n")
            .nth(1)
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .to_owned()
    };
    let commit = |text: &str| {
        f.write(file, text);
        f.git(&["add", "-A"]);
        f.git(&["commit", "-qm", "Set up the Builder"]);
    };
    commit(&agent("Read, Edit, Bash, WebSearch"));
    f.plays(1, BUILDS);
    assert_eq!(f.plumb(&["run"]).0, 0);
    assert_eq!(tools(1), "Read,Edit,Bash,WebSearch");
    assert!(f.given("args", 1).contains("--model\nhaiku\n"));
    assert!(
        f.given("args", 1)
            .contains("--allowedTools\nBash,WebSearch\n")
    );
    assert!(
        f.given("prompt", 1)
            .contains("# From this repo\n\nBe brief.")
    );

    // Turned off, it isn't in the next run, and Claude Code having it anyway ends the run.
    commit(&agent("Read, Edit, Bash"));
    f.plays(2, BUILDS);
    assert_eq!(f.plumb(&["run", "LATER"]).0, 0);
    assert_eq!(tools(2), "Read,Edit,Bash");
    assert!(!f.given("args", 2).contains("WebSearch"));

    let g = Factory::new("tools-extra");
    for n in 1..=3 {
        g.plays(n, "echo '{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"x\",\"tools\":[\"Telnet\"]}'; sleep 300\n");
    }
    let (_, out) = g.plumb(&["run"]);
    assert!(
        out.contains("Claude Code gave the builder Telnet, which is off"),
        "{out}"
    );

    commit(&agent("Read, Telnet"));
    let (code, out) = f.plumb(&["lint"]);
    assert_eq!(code, 1);
    assert_eq!(out.matches("bad-agent").count(), 1, "{out}");
    assert!(
        out.contains("intent/agents/builder.md:5:15  error  bad-agent"),
        "{out}"
    );
    let (code, out) = f.plumb(&["run"]);
    assert_eq!(code, 2);
    assert!(out.contains("Telnet isn't a tool"), "{out}");
}

/// VERIFY-1.
#[test]
fn each_spec_has_a_result() {
    let f = Factory::new("check");
    f.write(
        "intent.toml",
        "[checks]\ntest = \"sh tests.sh {name}\"\ntest_passed = \"{name} ... ok\"\n",
    );
    // Like most test tools: it succeeds when no test has the name.
    f.write(
        "tests.sh",
        "for t in says_hello never_says_bye; do case $t in *$1*) echo \"test $t ... ok\";; esac; done\n",
    );
    let spec = f.read("intent/features/READY.md");
    let (head, _) = spec.split_once("- **READY-1**").unwrap();
    let mut text = head.to_owned();
    for (n, check) in [
        "test says_hello",
        "command echo no such thing; exit 3",
        "test says_bye",
        "hand: hien",
    ]
    .iter()
    .enumerate()
    {
        text += &format!(
            "- **READY-{}** A thing.\n  - Done when: x.\n  - Checked by: {check}\n",
            n + 1
        );
    }
    f.write("intent/features/READY.md", &text);
    let (code, out) = f.plumb(&["check", "READY"]);
    assert_eq!(code, 1);
    assert_eq!(
        out,
        "READY-1  passed\n    test says_hello\n      test says_hello ... ok\n\
         READY-2  failed\n    command echo no such thing; exit 3\n      echo no such thing; exit 3\n      no such thing\n\
         READY-3  failed (not found)\n    test says_bye\n      sh tests.sh says_bye\n      succeeded, but never said “says_bye ... ok”\n\
         READY-4  waits for a person\n    hand: hien\n      hien checks this\n\
         \n4 checked, 2 failed\n"
    );
    assert_eq!(f.plumb(&["check", "READY"]).1, out, "the same every time");
    assert_eq!(f.plumb(&["check", "READY-1"]).0, 0);
    assert!(f.plumb(&["check"]).1.contains("LATER-2  failed"));
    assert_eq!(f.calls(), 0);

    // With no way given to run a test, it says so instead of passing.
    f.write("intent.toml", "");
    assert!(f.plumb(&["check", "READY-1"]).1.contains("add `test = "));
}

/// VERIFY-2.
#[test]
fn validator_never_sees_the_reasons() {
    let f = Factory::new("validator");
    f.plays(
        1,
        "echo '{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"BECAUSE I said\"}]}}'\n\
         echo hello > hello.txt; echo bye > bye.txt; save 'BECAUSE it is easier'; handover\n",
    );
    // It looks through everything it has, then finds one spec unproven.
    f.plays(
        "v1",
        "ls -a . repo > \"$FAKE/desk\"; cp change.diff \"$FAKE/diff\"; grep -r BECAUSE . > \"$FAKE/found\"; echo >> \"$FAKE/found\"\n\
         answer '{\"specs\":[{\"id\":\"READY-1\",\"proven\":true,\"why\":\"Yes.\"},{\"id\":\"READY-2\",\"proven\":false,\"why\":\"Any file with bye in it passes.\"}]}'\n",
    );
    f.plays(
        2,
        "echo bye > bye.txt; echo more > more.txt; save 'Prove it'; handover\n",
    );
    let (code, out) = f.plumb(&["run"]);
    assert_eq!(code, 0, "{out}");

    let given = f.given("prompt", "v1");
    assert!(given.contains("- **READY-2** It says bye.\n  - Done when: bye.txt says bye."));
    assert!(given.contains("→ command grep -q bye bye.txt: passed."));
    assert!(f.wait_for("diff").contains("+++ b/hello.txt"));
    let desk = f.wait_for("desk");
    assert!(
        desk.contains("hello.txt") && !desk.contains(".git\n"),
        "{desk}"
    );
    assert_eq!(f.wait_for("found"), "\n");
    for what in ["prompt", "args"] {
        let g = f.given(what, "v1");
        assert!(!g.contains("BECAUSE") && !g.contains("--resume"), "{g}");
    }
    assert!(f.given("args", "v1").contains("--tools\nRead,Glob,Grep\n"));

    // The check passed, the spec didn't: the Builder hears why.
    let back = f.given("prompt", 2);
    assert!(back.contains(
        "READY-2\n  The checks pass but don't prove it: Any file with bye in it passes."
    ));
    assert!(!back.contains("READY-1\n  "));
}

/// VERIFY-3.
#[test]
fn no_third_try() {
    let f = Factory::new("third");
    for n in 1..=3 {
        f.plays(
            n,
            &format!("echo hello > hello.txt; echo try{n} > bye.txt; save Try; handover\n"),
        );
    }
    let (code, out) = f.plumb(&["run"]);
    assert_eq!(code, 1);
    assert_eq!(f.calls(), 2);
    assert!(
        out.contains("READY  Failed its checks twice, waits for you"),
        "{out}"
    );
    assert_eq!(
        out.matches("command grep -q bye bye.txt: failed").count(),
        2,
        "{out}"
    );
    assert!(
        f.given("prompt", 2)
            .contains("This isn't proven yet:\n\nREADY-2\n")
    );
    // Nothing was asked of the Validator, and nothing starts it again by itself.
    assert!(!f.dir.join("fake/countv").exists());
    assert!(
        f.plumb(&["run", "READY"])
            .1
            .contains("failed its checks twice")
    );
    f.plays(3, BUILDS);
    assert!(f.plumb(&["run"]).1.starts_with("LATER starts"));
}

/// VERIFY-4.
#[test]
fn stages_follow_the_run() {
    let f = Factory::new("stages");
    let wait = |file: &str| {
        format!(
            "echo here > \"$FAKE/{file}\"; until [ -f \"$FAKE/{file}.go\" ]; do sleep 0.05; done\n"
        )
    };
    f.plays(1, &format!("{}{BUILDS}", wait("build")));
    f.plays("v1", &format!("{}judge true Yes.\n", wait("judge")));
    let stage = || {
        let show = f.plumb(&["show", "READY"]).1;
        let at = show
            .split("Stage: ")
            .nth(1)
            .unwrap_or_else(|| panic!("{show}"));
        at.split_whitespace().next().unwrap().to_owned()
    };
    let listed = || f.plumb(&["next"]).1.contains("READY  The READY one");
    assert_eq!((stage(), listed()), ("Ready".into(), true));
    let mut run = f.start(&["run"]);
    for (file, name) in [("build", "Executing"), ("judge", "Checking")] {
        f.wait_for(file);
        assert_eq!((stage(), listed()), (name.into(), false));
        std::fs::write(f.dir.join(format!("fake/{file}.go")), "").unwrap();
    }
    assert!(run.wait().unwrap().success());
    assert_eq!((stage(), listed()), ("Accept".into(), false));
    assert!(f.plumb(&["next"]).1.contains("HELD  Decided"));
}

/// MASTER-1.
#[test]
fn master_is_only_stricter() {
    let looks = |f: &Factory| {
        let n = std::fs::read_to_string(f.dir.join("fake/countm")).unwrap_or_default();
        n.trim().parse::<u32>().unwrap_or(0)
    };

    // It holds the first ready feature and clears one whose needs aren't done.
    let f = Factory::new("master");
    let why = "It changes the same page as LATER, which makes it pointless.";
    f.plays(
        "m1",
        &format!(
            "echo x > notes.txt; echo x > left.txt\n\
             master \"$(hold READY '{why}')\" \"$(clear HELD)\" \"$(clear LATER)\"\n"
        ),
    );
    f.plays(
        1,
        &format!("git status --porcelain > \"$FAKE/left\"; echo >> \"$FAKE/left\"; {BUILDS}"),
    );
    let held = format!(
        "  READY  Decided  The READY one\n     the Master: {why}\n     `plumb lift READY` lifts the hold\n"
    );
    let needs = "  HELD  Decided  The HELD one\n     READY: not done\n";
    let before = f.plumb(&["next"]).1;
    assert!(before.contains("1. READY") && before.contains(needs));

    let (code, out) = f.plumb(&["run"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("READY  Held by the Master"), "{out}");
    assert!(out.contains(why) && out.contains("LATER starts"), "{out}");
    assert_eq!((looks(&f), f.calls()), (1, 1));
    assert!(f.given("prompt", 1).contains("Build the feature LATER"));
    assert_eq!(f.wait_for("left"), "\n", "what the Master left is gone");
    assert_eq!(
        f.git(&["branch", "--format=%(refname:short)"]),
        "main\nplumb/LATER\n"
    );
    // It was shown what is ready, in order, and can only read.
    let asked = f.given("prompt", "m1");
    assert!(
        asked.contains("1. READY, “The READY one”: `intent/features/READY.md`\n2. LATER,"),
        "{asked}"
    );
    assert!(asked.contains("- HELD, Decided: `intent/features/HELD.md`\n  READY: not done"));
    assert!(f.given("args", "m1").contains("--tools\nRead,Glob,Grep\n"));

    let next = f.plumb(&["next"]).1;
    assert_eq!(
        next,
        format!("Nothing is ready to build.\n\nWaiting\n{needs}{held}")
    );
    let show = f.plumb(&["show", "READY"]).1;
    assert!(
        show.contains(&format!("Stage: Decided\n  waits for the Master: {why}")),
        "{show}"
    );

    // Nothing starts what is held or waits, and the Master isn't even asked.
    for (args, says) in [
        (&["run"][..], "Nothing is ready to build"),
        (&["run", "READY"], why),
        (&["run", "HELD"], "READY: not done"),
        (&["lift", "HELD"], "the Master doesn't hold HELD"),
        (&["send-back", "READY", "Do it"], "READY has no run"),
    ] {
        let (code, out) = f.plumb(args);
        assert!(code == 2 && out.contains(says), "{args:?}: {out}");
    }
    assert_eq!((looks(&f), f.calls()), (1, 1));
    assert_eq!(f.plumb(&["next"]).1, next);

    // The owner lifts it, and their word is the last.
    let (code, out) = f.plumb(&["lift", "READY"]);
    assert!(
        code == 0 && out.contains("READY is no longer held"),
        "{out}"
    );
    assert!(f.plumb(&["lift", "READY"]).1.contains("doesn't hold READY"));
    assert_eq!(
        f.plumb(&["next"]).1,
        format!(
            "Ready to build, in order\n  1. READY  The READY one\n     \
             mission 1, M-ONE · unblocks 1 feature · agreed 2026-01-01\n\nWaiting\n{needs}"
        )
    );
    f.plays(2, BUILDS);
    let (code, out) = f.plumb(&["run"]);
    assert!(code == 0 && out.starts_with("READY starts"), "{out}");
    assert_eq!((looks(&f), f.calls()), (1, 2));

    // A Master that clears everything changes nothing for what waits: not when it has answered,
    // and not for a run that names it.
    let f = Factory::new("master-clears");
    f.plays(
        1,
        &format!(
            "echo here > \"$FAKE/begun\"; until [ -f \"$FAKE/go\" ]; do sleep 0.05; done; {BUILDS}"
        ),
    );
    let mut run = f.start(&["run"]);
    f.wait_for("begun");
    assert_eq!(looks(&f), 1);
    let next = f.plumb(&["next"]).1;
    assert!(next.contains("1. LATER") && next.contains(needs), "{next}");
    std::fs::write(f.dir.join("fake/go"), "").unwrap();
    assert!(run.wait().unwrap().success());
    let (code, out) = f.plumb(&["run", "HELD"]);
    assert!(
        code == 2 && out.contains("it's in Decided.\n  READY: not done"),
        "{out}"
    );
    assert_eq!(f.calls(), 1);

    // It can't hold what isn't ready either, and a named feature that it holds isn't swapped for
    // another.
    let f = Factory::new("master-named");
    f.plays(
        "m1",
        "master \"$(hold HELD No.)\" \"$(clear READY)\" \"$(hold LATER Wait.)\"\n",
    );
    let (code, out) = f.plumb(&["run", "LATER"]);
    assert_eq!((code, f.calls()), (1, 0), "{out}");
    assert!(out.contains("LATER  Held by the Master"), "{out}");
    let next = f.plumb(&["next"]).1;
    assert!(next.contains("1. READY") && next.contains(needs), "{next}");
    assert!(next.contains("the Master: Wait."), "{next}");

    // Stopped while it looks, nothing was begun: the next run asks again, and can't skip it.
    let f = Factory::new("master-stop");
    f.plays("m1", "echo $$ > \"$FAKE/self\"; exec sleep 300\n");
    let mut run = f.start(&["run"]);
    let pid = f.wait_for("self");
    assert!(f.plumb(&["runs"]).1.contains("READY  The Master looks"));
    let (code, out) = f.plumb(&["stop"]);
    assert!(code == 0 && out.contains("Nothing was begun"), "{out}");
    run.wait().unwrap();
    assert!(!is_alive(&pid));
    assert!(
        f.plumb(&["send-back", "READY", "Go"])
            .1
            .contains("has no run")
    );
    f.plays(
        "m2",
        "master \"$(hold READY Wait.)\" \"$(hold LATER Wait.)\"\n",
    );
    let (code, out) = f.plumb(&["run"]);
    assert_eq!((code, looks(&f), f.calls()), (1, 2, 0), "{out}");
}

/// ACCEPT-1.
#[test]
fn accept_merges_and_records() {
    let f = Factory::new("accept");
    // A remote that would show a push.
    let remote = f.dir.join("remote.git");
    f.git(&["clone", "-q", "--bare", ".", &remote.display().to_string()]);
    f.git(&["remote", "add", "origin", &remote.display().to_string()]);
    let pushed = || {
        let out = Command::new("git")
            .arg("-C")
            .arg(&remote)
            .args(["show-ref"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let before = pushed();
    assert!(f.plumb(&["accept", "READY"]).1.contains("READY has no run"));

    f.plays(
        1,
        &format!(
            "until [ -f \"$FAKE/go\" ]; do sleep 0.05; done; echo theirs > notes.txt; {BUILDS}"
        ),
    );
    let mut run = f.start(&["run"]);
    f.wait_for("cwd.1");
    let (code, out) = f.plumb(&["accept", "READY", "--yes"]);
    assert!(code == 2 && out.contains("READY isn't proven yet"), "{out}");
    std::fs::write(f.dir.join("fake/go"), "").unwrap();
    assert!(run.wait().unwrap().success());

    // Not without a yes, and not over the owner's own changes.
    let start = f.git(&["rev-parse", "main"]);
    let (code, out) = f.plumb(&["accept", "READY"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("- **READY-2** It says bye.\n  - Done when: bye.txt says bye."),
        "{out}"
    );
    assert!(
        out.contains("    passed: command grep -q bye bye.txt"),
        "{out}"
    );
    assert!(
        out.contains("the Validator: It would fail otherwise."),
        "{out}"
    );
    assert!(out.contains("Not merged."), "{out}");
    for (file, text) in [("notes.txt", "mine\n"), ("hello.txt", "mine\n")] {
        f.write(file, text);
        let (code, out) = f.plumb(&["accept", "READY", "--yes"]);
        assert!(
            code == 2 && out.contains(&format!("the same files:\n  {file}")),
            "{out}"
        );
        assert_eq!(f.read(file), text);
        f.git(&["checkout", "-q", "."]);
        f.git(&["clean", "-qfd"]);
    }
    assert_eq!(f.git(&["rev-parse", "main"]), start);

    // A change the merge doesn't touch is left as it is.
    f.write(
        "intent/goals/ONE.md",
        &f.read("intent/goals/ONE.md").replace("# ONE", "# One"),
    );
    let mine = f.git(&["diff"]);
    let (code, out) = f.plumb(&["accept", "READY", "--yes"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(f.git(&["diff"]), mine);
    assert_eq!(f.read("hello.txt"), "hello\n");
    let merge = f.git(&["rev-parse", "--short=7", "main~1"]);
    let merge = merge.trim();
    assert_eq!(
        f.git(&["rev-list", "--parents", "-1", merge])
            .split_whitespace()
            .count(),
        3
    );
    assert!(
        f.git(&["show", "-s", "--format=%B", merge])
            .contains("Spec: READY-1\nSpec: READY-2\n")
    );
    let ledger = f.read("intent/_foundation/status.md");
    for n in [1, 2] {
        let row = ledger
            .lines()
            .rfind(|l| l.starts_with(&format!("| READY-{n} |")))
            .unwrap();
        assert!(
            row.contains("| built |") && row.ends_with(&format!("| commit {merge} |")),
            "{row}"
        );
    }
    assert!(
        !Path::new(f.given("cwd", 1).trim()).exists(),
        "the copy is gone"
    );
    assert_eq!(pushed(), before);

    // It's done, and what needed it can start.
    assert!(f.plumb(&["show", "READY"]).1.contains("Stage: Done"));
    assert!(f.plumb(&["next"]).1.contains("1. HELD"));
    assert!(
        f.plumb(&["runs"])
            .1
            .contains(&format!("READY  Accepted as {merge}"))
    );
    assert!(f.plumb(&["accept", "READY"]).1.contains("READY has no run"));

    // What no longer fits is refused, and main is left alone.
    f.git(&["commit", "-qam", "Mine"]);
    f.plays(
        2,
        "echo hello and more > hello.txt; echo bye > bye.txt; save Say; handover\n",
    );
    assert_eq!(f.plumb(&["run", "HELD"]).0, 0);
    f.write("hello.txt", "hello you\n");
    f.git(&["commit", "-qam", "Say it to you"]);
    let at = f.checkout();
    let (code, out) = f.plumb(&["accept", "HELD", "--yes"]);
    assert_eq!(code, 2);
    assert!(out.contains("main has 1 newer commit"), "{out}");
    assert!(
        out.contains("nothing was merged") && out.contains("hello.txt"),
        "{out}"
    );
    assert_eq!(f.checkout(), at);
}

/// ACCEPT-2.
#[test]
fn words_arrive_unchanged() {
    let f = Factory::new("words");
    f.plays(1, BUILDS);
    assert_eq!(f.plumb(&["run"]).0, 0);
    f.plays(
        2,
        &format!(
            "echo here > \"$FAKE/begun\"; until [ -f \"$FAKE/go\" ]; do sleep 0.05; done; {BUILDS}"
        ),
    );
    let words = "  It's \"too\" quiet —\n\n\tsay  HELLO, $NAME `loud` #NOPE-1 \\o/ 🙂 ";
    let mut run = f.start(&["send-back", "READY", words]);
    f.wait_for("begun");
    assert!(f.plumb(&["show", "READY"]).1.contains("Stage: Executing"));
    assert!(
        f.given("prompt", 2)
            .contains(&format!("The last is the newest.\n\n{words}\n"))
    );
    assert!(f.given("args", 2).contains("--resume\ns1\n"));
    assert!(
        f.plumb(&["send-back", "READY", "more"])
            .1
            .contains("is being worked on")
    );
    std::fs::write(f.dir.join("fake/go"), "").unwrap();
    run.wait().unwrap();

    // Kept with the run, and still there once it's accepted.
    let kept = || {
        let runs = f.dir.join("state/runs");
        let repo = std::fs::read_dir(runs)
            .unwrap()
            .flatten()
            .next()
            .unwrap()
            .path();
        let text = std::fs::read_to_string(repo.join("READY.1/run.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        v["words"][0].as_str().unwrap().to_owned()
    };
    assert_eq!(kept(), words);
    assert!(f.plumb(&["show", "READY"]).1.contains("Stage: Accept"));
    assert_eq!(f.plumb(&["accept", "READY", "--yes"]).0, 0);
    assert_eq!(kept(), words);
}

/// SHOTS-1. The app itself is opened only when `plumb check` asks for this test (PLUMB_SHOTS):
/// it needs a screen, and an ordinary `cargo test` shouldn't put a window in front of anyone.
#[test]
fn a_shot_is_taken() {
    let f = Factory::new("shots");
    let spec = f.read("intent/features/READY.md");
    let spec = spec
        .replace("command grep -q hello hello.txt", "shot front")
        .replace("command grep -q bye bye.txt", "shot nowhere");
    f.write("intent/features/READY.md", &spec);
    assert!(f.plumb(&["check", "READY-1"]).1.contains("add `shot = "));
    f.write(
        "intent.toml",
        "[checks]\nshot = \"sh shot.sh {name} {picture}\"\n",
    );
    f.write(
        "shot.sh",
        "[ $1 = front ] && echo a picture > \"$2\"; echo looked for $1\n",
    );
    let check = |id: &str| {
        let out = f
            .command(&["check", id])
            .env("TMPDIR", &f.dir)
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let picture = f.dir.join("plumb-pictures/front.png");
    assert!(check("READY-1").contains(&format!(
        "READY-1  passed\n    shot front\n      {}\n",
        picture.display()
    )));
    assert_eq!(std::fs::read_to_string(&picture).unwrap(), "a picture\n");
    let out = check("READY-2");
    assert!(
        out.contains("READY-2  failed (not found)") && out.contains("looked for nowhere"),
        "{out}"
    );
    // Yesterday's picture doesn't pass for today's.
    f.write("shot.sh", "exit 0\n");
    assert!(check("READY-1").contains("failed (not found)"));

    if std::env::var_os("PLUMB_SHOTS").is_none() {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let own = home.join("Library/Application Support/Plumb/state.json");
    let before = std::fs::read(&own).ok();
    let shot = |name: &str, to: &str| {
        let to = f.dir.join(to);
        let out = Command::new(root.join("scripts/shot.sh"))
            .arg(name)
            .arg(&to)
            .output()
            .unwrap();
        let said = [out.stdout, out.stderr].concat();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&said));
        std::fs::read(&to).ok()
    };
    let first = shot("read", "1.png").unwrap();
    assert!(first.starts_with(b"\x89PNG") && first.len() > 50_000);
    assert!(
        Some(&first) == shot("read", "2.png").as_ref(),
        "two runs differ"
    );
    assert!(
        Some(&first) != shot("issues", "3.png").as_ref(),
        "the steps did nothing"
    );
    assert_eq!(shot("no-such-steps", "4.png"), None);
    assert_eq!(
        std::fs::read(&own).ok(),
        before,
        "the person's own layout changed"
    );
}

/// SHOTS-2.
#[test]
fn validator_sees_the_picture() {
    let f = Factory::new("picture");
    let spec = f.read("intent/features/READY.md");
    f.write(
        "intent/features/READY.md",
        &spec.replace("command grep -q hello hello.txt", "shot front"),
    );
    f.write(
        "intent.toml",
        "[checks]\nshot = \"cp front.txt {picture}\"\n",
    );
    f.git(&["add", "-A"]);
    f.git(&["commit", "-qm", "Check it by a picture"]);
    let build = |shows: &str| format!("echo {shows} > front.txt; {BUILDS}");
    // The Validator goes by what is in the picture, and nothing else.
    let looks = "if grep -q hello pictures/front.png; then judge true Yes.; else\n\
                 judge false 'The picture shows something else.'; fi\n";
    f.plays(1, &build("goodbye"));
    f.plays("v1", looks);
    f.plays(2, &build("hello"));
    f.plays("v2", looks);
    let (code, out) = f.plumb(&["run"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        f.given("prompt", "v1")
            .contains("→ shot front: passed. The picture is `pictures/front.png`.")
    );
    assert!(f.given("prompt", 2).contains(
        "READY-1\n  The checks pass but don't prove it: The picture shows something else."
    ));
    let (_, out) = f.plumb(&["accept", "READY"]);
    let kept = out
        .lines()
        .find(|l| l.ends_with("pictures/front.png"))
        .unwrap();
    assert_eq!(std::fs::read_to_string(kept.trim()).unwrap(), "hello\n");
}
