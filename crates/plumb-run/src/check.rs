//! VERIFY-1: runs what each spec says proves it, and gives each spec its own result and proof.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use plumb_core::config::Checks;
use plumb_core::model::{Check, CheckKind};
use serde::{Deserialize, Serialize};

use crate::proc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Passed,
    Failed,
    /// The command succeeded, but nothing with the test's name ran.
    NotFound,
    /// Only a person can tell.
    Person,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Passed => "passed",
            Outcome::Failed => "failed",
            Outcome::NotFound => "failed (not found)",
            Outcome::Person => "waits for a person",
        }
    }

    pub fn failed(self) -> bool {
        matches!(self, Outcome::Failed | Outcome::NotFound)
    }
}

/// One `Checked by:` line and how it went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proof {
    pub check: String,
    pub outcome: Outcome,
    /// What shows it: the line that says the test passed, or the end of the output.
    pub shows: String,
    /// The picture a `shot` took (SHOTS-1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checked {
    pub spec: String,
    pub proofs: Vec<Proof>,
    /// The Validator's word: whether the checks prove the `Done when`, and why (VERIFY-2).
    pub judged: Option<(bool, String)>,
}

impl Checked {
    /// The worst of its checks, and failed when the Validator says they prove nothing.
    pub fn outcome(&self) -> Outcome {
        let has = |o: Outcome| self.proofs.iter().any(|p| p.outcome == o);
        if has(Outcome::Failed) {
            Outcome::Failed
        } else if has(Outcome::NotFound) {
            Outcome::NotFound
        } else if self.judged.as_ref().is_some_and(|(ok, _)| !ok) {
            Outcome::Failed
        } else if has(Outcome::Person) {
            Outcome::Person
        } else {
            Outcome::Passed
        }
    }
}

/// Runs the checks of each spec in `repo`, in the order given, and puts the pictures they take
/// in `pictures`. None when `seconds` ran out.
pub fn run(
    repo: &Path,
    how: &Checks,
    pictures: &Path,
    specs: &[(String, Vec<Check>)],
    seconds: Option<u64>,
    step: &mut dyn FnMut(&str),
) -> Result<Option<Vec<Checked>>, String> {
    let until = seconds.map(|s| Instant::now() + Duration::from_secs(s));
    // Specs can share a check; it runs once.
    let mut known: BTreeMap<String, Proof> = BTreeMap::new();
    let mut out = Vec::new();
    for (spec, checks) in specs {
        let mut proofs = Vec::new();
        for c in checks {
            let name = c.to_string();
            if !known.contains_key(&name) {
                step(&name);
                let Some(p) = one(repo, how, pictures, c, until)? else {
                    return Ok(None);
                };
                known.insert(name.clone(), p);
            }
            proofs.extend(known.get(&name).cloned());
        }
        out.push(Checked {
            spec: spec.clone(),
            proofs,
            judged: None,
        });
    }
    Ok(Some(out))
}

fn one(
    repo: &Path,
    how: &Checks,
    pictures: &Path,
    c: &Check,
    until: Option<Instant>,
) -> Result<Option<Proof>, String> {
    let proof = |outcome: Outcome, shows: String| {
        Ok(Some(Proof {
            check: c.to_string(),
            outcome,
            shows,
            picture: None,
        }))
    };
    let named = |line: &Option<String>| line.as_ref().map(|l| l.replace("{name}", &c.value));
    let line = match c.kind {
        CheckKind::Hand => return proof(Outcome::Person, format!("{} checks this", c.value)),
        CheckKind::Command => Some(c.value.clone()),
        CheckKind::Test => named(&how.test),
        CheckKind::Shot => named(&how.shot),
    };
    let picture = pictures.join(format!("{}.png", c.value));
    let line = line.map(|l| {
        let quoted = format!("'{}'", picture.display().to_string().replace('\'', "'\\''"));
        l.replace("{picture}", &quoted)
    });
    let Some(line) = line else {
        let key = c.to_string();
        let key = key.split(' ').next().unwrap_or_default();
        return proof(
            Outcome::Failed,
            format!(
                "intent.toml doesn't say how to run it: add `{key} = \"… {{name}}{}\"` under [checks]",
                if c.kind == CheckKind::Shot {
                    " {picture}"
                } else {
                    ""
                }
            ),
        );
    };
    if c.kind == CheckKind::Shot {
        // An old picture must never pass for a new one.
        let _ = std::fs::remove_file(&picture);
        std::fs::create_dir_all(pictures).map_err(|e| format!("{}: {e}", pictures.display()))?;
    }
    let Some((status, text)) = shell(repo, &line, until)? else {
        return Ok(None);
    };
    if !status.success() {
        return proof(Outcome::Failed, format!("{line}\n{}", tail(&text, 25)));
    }
    if c.kind == CheckKind::Shot {
        if !picture.metadata().is_ok_and(|m| m.len() > 0) {
            return proof(
                Outcome::NotFound,
                format!("{line}\ntook no picture. {}", tail(&text, 5)),
            );
        }
        return Ok(Some(Proof {
            check: c.to_string(),
            outcome: Outcome::Passed,
            shows: picture.display().to_string(),
            picture: Some(picture),
        }));
    }
    if c.kind != CheckKind::Test {
        return proof(Outcome::Passed, line);
    }
    let passed = how.test_passed.as_deref().unwrap_or("{name}");
    let passed = passed.replace("{name}", &c.value);
    match text.lines().find(|l| has_word(l, &passed)) {
        Some(l) => proof(Outcome::Passed, l.trim().to_owned()),
        None => proof(
            Outcome::NotFound,
            format!("{line}\nsucceeded, but never said “{passed}”"),
        ),
    }
}

/// `text` somewhere in the line, and not as the end of a longer name.
fn has_word(line: &str, text: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    line.match_indices(text).any(|(i, m)| {
        let before = line[..i].chars().next_back();
        let after = line[i + m.len()..].chars().next();
        !before.is_some_and(part) && !after.is_some_and(part)
    })
}

pub(crate) fn tail(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.trim_end().lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// Runs a line as the owner's shell would, with its output kept together in order. What it
/// leaves running ends with it.
fn shell(
    repo: &Path,
    line: &str,
    until: Option<Instant>,
) -> Result<Option<(ExitStatus, String)>, String> {
    let io = |e: std::io::Error| format!("{line}: {e}");
    let path = std::env::temp_dir().join(format!("plumb-check-{}", std::process::id()));
    let file = File::create(&path).map_err(io)?;
    let mut child = Command::new("sh")
        .args(["-c", line])
        .current_dir(repo)
        .stdin(Stdio::null())
        .stdout(file.try_clone().map_err(io)?)
        .stderr(file)
        .spawn()
        .map_err(io)?;
    let mut seen: proc::Seen = proc::started(child.id())
        .map(|s| (child.id(), s))
        .into_iter()
        .collect();
    let mut looked = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().map_err(io)? {
            break Some(s);
        }
        if until.is_some_and(|u| Instant::now() >= u) {
            break None;
        }
        if looked.elapsed() > Duration::from_secs(1) {
            proc::follow(&mut seen);
            looked = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    proc::end(&mut seen);
    let _ = child.wait();
    let text = std::fs::read(&path).map_err(io)?;
    let _ = std::fs::remove_file(&path);
    Ok(status.map(|s| (s, String::from_utf8_lossy(&text).into_owned())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_longer_name_is_another_test() {
        assert!(has_word("test a::says_hello ... ok", "says_hello ... ok"));
        assert!(has_word("says_hello ... ok", "says_hello ... ok"));
        assert!(!has_word(
            "test a::never_says_hello ... ok",
            "says_hello ... ok"
        ));
        assert!(!has_word("says_hello_twice", "says_hello"));
        assert!(has_word("é says_hello é", "says_hello"));
    }
}
