# agentdisk on a build server or in a container

Build machines fill up too, and nobody is watching the disk on a CI runner. This page shows how to
use agentdisk there: install the binary, check that a job fits before it starts, read the scan as
JSON, and what to do when the runner is out of room.

`apply`, `restore`, `purge` and `compact` need a person at a terminal by design. A CI job can scan,
explain, plan and check, but it cannot delete files on its own. Free space on builders with a
throwaway disk by throwing the disk away, or by running cleanup in a separate, human-approved step.

## Install the binary on a runner

Linux runners (the script installs into `~/.local/bin` for the current user only, no root):

```sh
curl -fsSL https://raw.githubusercontent.com/laaielichter/Agentdisk/main/scripts/install.sh | sh
export PATH="$HOME/.local/bin:$PATH"
agentdisk --version
```

Windows runners, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/laaielichter/Agentdisk/main/scripts/install.ps1 | iex
$env:PATH = "$env:LOCALAPPDATA\Programs\agentdisk;$env:PATH"
agentdisk --version
```

With Node.js already on the runner you can skip the install step and call
`npx -y @laaielichter/agentdisk` with the same arguments as `agentdisk`.

In a container, install into the image during the build, for example:

```dockerfile
FROM ubuntu:24.04
RUN apt-get update && apt-get install -y --no-install-recommends curl ca-certificates git \
    && curl -fsSL https://raw.githubusercontent.com/laaielichter/Agentdisk/main/scripts/install.sh | sh \
    && rm -rf /var/lib/apt/lists/*
ENV PATH="/root/.local/bin:${PATH}"
```

`agentdisk scan` reads git worktrees and agent folders, so the checkout must be present in the job
(for example with `actions/checkout`). Scanning never writes to disk.

## Ask before a big job: `fit --need`

`agentdisk fit` answers with its exit code: `0` when the work fits, `1` when it does not. Use it as
a gate before a large install or build.

```sh
agentdisk fit --need 20 || { echo "not enough disk for this job"; exit 1; }
```

For a repository checkout, ask about worktrees too:

```sh
agentdisk fit . --worktrees 5
```

`fit --need 20` checks the free space on the drives that matter (the home drive and the drive with
the working tree) against the configured `min_free_gb` limit, which defaults to 20 GB. Use
`--free 30` or the flags shown in `agentdisk fit --help` to ask for a different amount.
`--json` gives the same answer as a machine-readable object.

## One complete CI job

This GitHub Actions job installs agentdisk, checks that 20 GB are free before a large build, saves
the scan as JSON for a dashboard step, and fails the job early when the disk does not fit.

```yaml
name: disk-guard
on: [push, pull_request]

jobs:
  disk:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install agentdisk
        run: |
          curl -fsSL https://raw.githubusercontent.com/laaielichter/Agentdisk/main/scripts/install.sh | sh
          echo "$HOME/.local/bin" >> "$GITHUB_PATH"

      - name: Check that 20 GB are free
        run: agentdisk fit --need 20

      - name: Save a scan for the dashboard
        if: always()
        run: |
          agentdisk config --init || true
          agentdisk scan -p . --json > agentdisk-scan.json

      - uses: actions/upload-artifact@v4
        if: always()
        with:
          name: agentdisk-scan
          path: agentdisk-scan.json
```

If the `fit` step exits 1, the job stops there with a clear message instead of failing halfway
through a build with `ENOSPC`.

## `scan --json` for a dashboard

Every read command has `--json`. Pipe it to `jq`, store it as an artifact, or load it into your
monitoring:

```sh
agentdisk scan -p . --json | jq '.summary'
agentdisk check --json
```

The shapes are documented in [json.md](json.md). `check --json` is useful for hooks and cron jobs:
it returns a warning when free space is below `min_free_gb` or worktrees exceed `max_worktrees`
(both default to 20).

## When it does not fit

1. Read the message from `fit`. It names the shortfall and how many worktrees fit.
2. On a self-hosted runner, a person at a terminal can look at `agentdisk plan -p <folder> --free 20`,
   then run `agentdisk apply <plan-id>` and `agentdisk purge` later. Those steps ask for a typed
   code, and quarantine sits on the same drive, so space comes back only after `purge`.
3. On a hosted, throwaway runner, let the job fail early and rerun it on a fresh machine. There is
   nothing to keep.
4. Never add `apply` or `purge` to an automated job: the MCP server and the CLI both require a human
   at a terminal for a reason.

Questions or a setup that is missing here? Open an issue or a draft pull request, and see
[clients.md](clients.md) for connecting an agent to the same binary.
