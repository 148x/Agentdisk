# agentdisk

**Disk cleanup for AI coding agents, with undo.** See what Claude Code, Cursor, Codex and 32 more agents and
tools left on your disk, check if the next git worktrees still fit, and get your space back without losing work.
A command line tool and an MCP server for Windows, macOS and Linux.

```sh
npx @laaielichter/agentdisk scan -p ~/Projects               # what is there; changes nothing
npx @laaielichter/agentdisk fit ~/Projects/app --worktrees 5 # will five more worktrees fit?
npx @laaielichter/agentdisk plan -p ~/Projects --free 20     # plan just enough to free 20 GB
```

Or install it with `npm install -g @laaielichter/agentdisk`; the command is then `agentdisk`.

## Use it from your agent

Any client that speaks MCP:

```json
{ "mcpServers": { "agentdisk": { "command": "npx", "args": ["-y", "@laaielichter/agentdisk", "mcp"] } } }
```

Claude Code: `claude mcp add agentdisk -- npx -y @laaielichter/agentdisk mcp`

An agent can look and plan. It has no tool to move or delete files: a person applies a plan in the terminal, items
go to quarantine first, and `agentdisk restore` puts them back.

This package holds the release binaries for x64 and ARM64. It has no dependencies, no install script and no network
code. More: [website](https://laaielichter.github.io/Agentdisk/) ·
[documentation](https://github.com/laaielichter/Agentdisk#readme) ·
[client setup](https://github.com/laaielichter/Agentdisk/blob/main/docs/clients.md) ·
[changelog](https://github.com/laaielichter/Agentdisk/blob/main/CHANGELOG.md)
