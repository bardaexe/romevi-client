# The agent runner

Settings › Developer › Agent runner runs an agent from inside the launcher. The player picks an
installed agent (Claude Code, Codex CLI or Gemini CLI), a project and describes the problem; the
launcher starts the agent without a terminal and shows what it does.

If you were started this way, the first part of your prompt says so ("VILauncher agent runner").

## What you get

- Your working folder is the project's clone, `<workspace>/repos/<slug>`.
- The `vilauncher` MCP server is connected (the agent kit's `vilauncher-mcp.mjs`). Use it for
  everything that touches the launcher or the build.
- A folder for patch files outside the workspace, named in the prompt. `patch_export` and
  `report` write there.
- Claude Code may also read, search and edit files in the clone and run `git status`, `diff`,
  `log`, `show`, `branch` and `switch`. Other shell commands are refused.
- Nobody answers questions while you run. Do the work, then end with a short summary: what you
  found, what you changed, what is left for the player.

## Approvals

The launcher sets `VILAUNCHER_APPROVALS` for the MCP server. Then every changing tool
(`patch_apply`, `fix`, `test`, `dev_run`) waits for the player instead of running:

1. The server writes `<dir>/<id>.request.json`: `{tool, args, summary, detail}`. `detail` is the
   patch's text for `patch_apply` (cut at 24 000 characters) and the clone's `patch-status` for
   the others.
2. The launcher shows the request in its window with Approve and Deny.
3. The launcher writes `<dir>/<id>.response.json`: `{approved, note}`.
4. The tool runs only if approved. No answer in 10 minutes counts as no.

`confirm` is not needed in this mode: the player's answer replaces it. A denial comes back as an
error: do not call the same tool the same way again. Say what you wanted to do and why, then
stop.

## Approve every step automatically

The player can turn on "Approve every step automatically" (with its own warning, asked each time
it goes on). The launcher then answers each request itself with `{approved: true, note: "auto"}`;
the step still shows in the window, marked auto-approved, and in the run's transcript and
`logs/agent-actions.log`. It needs Developer mode and agent access, and turns off with either.
Behave the same way either way: small changes, the patch shown in your summary.

## Files

- `<workspace>/agent/approvals/<run>/`: the requests and responses of a run (removed at its end).
- `<workspace>/logs/agent-runs/<slug>-<stamp>.jsonl`: the whole run, the agent's JSON stream line
  by line plus the launcher's own lines (start, requests, answers, end), scrubbed of the player's
  name and folders.
