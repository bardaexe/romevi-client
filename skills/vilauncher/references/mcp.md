# The MCP server

`<kit>/vilauncher-mcp.mjs` is an MCP server over stdio (newline-delimited JSON-RPC). Each tool
runs one agent-tool command with `--json`, under the agent tool's rules.

## Tools

| Tool | Agent-tool command | Changes |
| --- | --- | --- |
| `status` | `status` | No |
| `projects` | `projects` | No |
| `doctor` | `doctor` | No |
| `log` (`repo`, `entry?`) | `log` | No |
| `logs` (`repo`) | `logs` | No |
| `game_logs` (`repo`, `tail?`) | `game-logs` | No |
| `patch_status` (`repo`) | `patch-status` | No |
| `patch_export` (`repo`, `out`) | `patch-export` | Writes a new file only |
| `report` (`repo`, `out`) | `report` | Writes a new file only |
| `patch_apply` (`repo`, `file`, `confirm`) | `patch-apply --yes` | Yes |
| `fix` (`repo`, `confirm`) | `fix --yes` | Yes |
| `test` (`repo`, `clippy?`, `confirm`) | `test --yes` | Yes |
| `deps` (`repo?`) | `deps` | No |
| `dev_run` (`repo`, `confirm`) | `dev-run --yes` | Yes |
| `runs` (`repo`) | `runs` | No |
| `run_log` (`repo`, `entry?`, `tail?`) | `run-log` | No |
| `harness_run` (`repo`, `scenario?`, `minutes?`, `confirm`) | `harness` | Yes |
| `harness_list` (`repo`) | `harness-list` | No |
| `harness_results` (`repo`, `last?`) | `harness-results` | No |

`confirm: true` means the player has seen what the call changes and agreed. Do not set it
before you have shown them the patch or explained the action and got a yes.

## Registering it

Settings › Developer › AI agents › Connect an agent copies these with the kit's real path.

| Client | How |
| --- | --- |
| Claude Code | `claude mcp add --transport stdio vilauncher -- node <kit>/vilauncher-mcp.mjs` |
| Codex CLI | `codex mcp add vilauncher -- node <kit>/vilauncher-mcp.mjs` |
| Cursor | `.cursor/mcp.json` (project) or `~/.cursor/mcp.json` |
| Gemini CLI | `.gemini/settings.json` (project) or `~/.gemini/settings.json` |

JSON for Cursor, Gemini and other clients:

```json
{
  "mcpServers": {
    "vilauncher": { "command": "node", "args": ["<kit>/vilauncher-mcp.mjs"] }
  }
}
```

In JSON on Windows, write the path with `/` or `\\`.

## When the server is missing

If no `vilauncher` tools are in your list, the player has not registered it. Offer the
command above, or fall back to the CLI and then the agent tool. If the kit folder does not
exist, Developer mode is off: ask the player to turn it on (Settings › Developer).
