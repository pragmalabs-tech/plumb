---
id: AGENTS
goals: [STEER-BY-SPECS]
journey: read
milestone: M17
owner: hien
---

# See and set up every agent

A list of the agents, what each does now, and what it may use.

## Purpose

To leave the work to agents, the owner has to know who does what, and what each can't do.

## Specs

- **AGENTS-1** Agents lists each agent with its job, what it does now, its model, its tools and its time limit.
  - Done when: each job has one row whether or not it has a file; what it does now is the same as in `plumb runs`; and what it must never do is shown and can't be changed.
  - Checked by: test agents_are_listed
  - Checked by: shot agents
  - Needs: RUN-7
- **AGENTS-2** You change its model, tools and time with a click, and the next run uses them.
  - Done when: turning a tool off changes one line in its file in `intent/agents/`, commits it on `main`, and leaves out that tool in the next run.
  - Checked by: test set_up_an_agent
  - Needs: AGENTS-1
- **AGENTS-3** You choose which of the repo's skills an agent has.
  - Done when: the skills in `.claude/skills/` are listed with what they do, and a skill that is off isn't offered to that agent in the next run.
  - Checked by: test skills_are_per_agent
  - Needs: AGENTS-2
- **AGENTS-4** You choose which of the repo's MCP servers an agent can use.
  - Done when: the servers in `.mcp.json` are listed, each is off until you turn it on, and one that is off isn't given to that agent in the next run.
  - Checked by: test servers_are_per_agent
  - Needs: AGENTS-2
