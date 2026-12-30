# My disk is full, now what?

You are out of space and in a hurry. This page is the short version: look, make a plan, get the
space back, and know what agentdisk leaves alone on purpose. It takes about two minutes to read.

## 1. Look

```sh
agentdisk check
```

`check` is fast and changes nothing. It warns when free space is low on the home drive or the drive
you work on, or when agent worktrees pile up. `agentdisk check --path ~/Projects` checks a specific
folder instead.

To see what is big, sorted:

```sh
agentdisk scan -p ~/Projects --top 10
```

You get three tables: agent and tool data, git worktrees, and dependency/build folders
(`node_modules`, `.venv`, `target/`, `.godot/`), plus what is really reclaimable. Nothing on disk
changes.

## 2. Make a plan for exactly the space you need

```sh
agentdisk plan -p ~/Projects --free 20
```

`--free 20` plans just enough to free 20 GB, cheapest to rebuild first. Leave out `--free` to plan
everything that is safe. The command writes a plan file and moves nothing; it prints the plan id.

Saved plans, newest first, with size and whether they were applied:

```sh
agentdisk plans
```

## 3. Apply, then purge

```sh
agentdisk apply <plan-id>
```

`apply` prints what it will move and asks you to type a code. Items move to quarantine on the same
drive, so `apply` is fast and can be undone with `agentdisk restore <plan-id>`.

Quarantine is on the same drive: **space comes back only after `purge`.**

```sh
agentdisk purge
```

`purge` deletes quarantined items older than 7 days (it asks you first). A plan you applied just now
is younger than that. To get its space back right away, name the plan and set the age to 0:

```sh
agentdisk purge --plan <plan-id> --older-than 0
```

`restore` stops working for items that were purged.

## What agentdisk leaves alone, and why

- Worktrees with uncommitted or untracked files, ignored files that are not build output (like
  `.env`), a lock from a running agent, or commits on no branch. That could be your only copy.
- Main worktrees, and branches are always kept.
- Transcripts, checkpoints, memories, settings, models and SDK downloads: always reported, never
  planned.
- Build folders that are tracked by git, or whose editor (Godot, Unity, Unreal) is running.
- Folders you put in `keep = [...]` in `config.toml`; a saved plan checks the keep list again when
  applied.

When in doubt, agentdisk keeps the data. Use `agentdisk explain <dir>` to see why a folder is kept
or may be cleaned.

## If it is still full

- A large folder that is not planned is usually protected for a good reason: open it, commit or
  back up what you need, then scan again.
- `agentdisk advise` points at shared stores (pnpm, uv), duplicate folders, caches, and Docker/WSL
  disks that `plan` does not clean.
- On Windows, `agentdisk compact <dir>` applies WOF compression to read-mostly folders.
- For AI agents that keep filling the disk, connect the MCP server so the agent can run `fit` before
  it starts: see [clients.md](clients.md).

Try the whole flow safely with sample data first: run `scripts/sample-projects.sh` (macOS/Linux)
and follow the printed commands.
