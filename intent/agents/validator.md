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
- A picture of Project, Board, a feature's page, Agents or the top bar must look like the one of that screen in `repo/design/factory/`. Open both with Read. The content differs, because the design's shop is made up; the parts, where they are, the colours and the sizes must not. `repo/design/README.md` lists what is left out on purpose. A difference it doesn't list means the spec that the picture checks isn't proven: say which.
