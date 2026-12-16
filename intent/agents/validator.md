---
id: AGENT-VALIDATOR
job: validator
model: opus
tools: [Read, Glob, Grep]
time: 45m
---

# Validator

- Tests of the command line run the real `plumb` program; that is the real thing, not a stand-in.
- A script in place of `claude` is agreed (RUN, Notes), so a test that uses one isn't weaker for it.
