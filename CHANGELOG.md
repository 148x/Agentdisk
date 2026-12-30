# Changelog

## Unreleased

## 0.6.0

- `apply --pick` lists the items of a plan in the terminal: choose with the arrow keys and the space bar. The checks and the question before anything moves stay the same. Thanks to @148x! (#189, #237)
- Letta Code: the local backend and the transcripts are found when `LETTA_CONFIG_DIR`, `LETTA_LOCAL_BACKEND_DIR` or `LETTA_TRANSCRIPT_ROOT` moves them, and the folder with provider sign-ins is protected. Thanks to @ruslanudintsev-ai for checking the source! (#277)

## 0.5.0

Almost all of this release was made by contributors. Thank you, @148x, @mbogdanov and @moaedsamer!

### For agents

- MCP progress: a client that asks for it hears how many folders were measured while a long scan, plan, advice, fit or size still runs. Thanks to @mbogdanov! (#180, #219)
- MCP prompts: `why_disk_full`, `will_worktrees_fit`, `free_space_safely` and `explain_folder` show up as ready-made commands in clients that support prompts. Thanks to @mbogdanov! (#182, #214)
- `agentdisk_fit` and `agentdisk_check` return structured results with a schema to clients on MCP 2025-06-18 or newer. Thanks to @148x! (#181, #226)
- `scan --agent <id>` (MCP `agent`) shows only the agents you name. Thanks to @148x! (#177, #210)

### On the command line

- Tab completion for bash, zsh, fish and PowerShell: `agentdisk completions <shell>`. Thanks to @148x! (#172, #225)
- `scan`, `plan`, `advise` and `fit` show one changing line in the terminal while they measure. Pipes, `--json` and the MCP server stay silent. Thanks to @mbogdanov! (#173, #227)
- `scan --save` keeps the totals of a scan, without paths, and `agentdisk history` shows how your disk use develops per week or month, per agent. Nothing is kept without `--save`. Thanks to @mbogdanov! (#193, #246)
- A typo gets a hint: `agentdisk sacn` answers "Did you mean `scan`?", and options work the same way. Thanks to @mbogdanov! (#168, #223)
- `check` tells you when quarantine holds items that are ready for `purge`, also in JSON as `quarantine_ready_bytes`. Thanks to @mbogdanov! (#170, #222)
- `skip = [...]` in `config.toml` leaves folders out of scans completely. Thanks to @148x! (#174, #211)
- `adapters --found` lists only the agents and tools on this computer. Thanks to @mbogdanov! (#169, #221)
- `adapters --test <file>` checks an adapter file you are writing and shows where its paths lead. Thanks to @148x! (#176, #212)
- `advise` and `explain` know the caches of ccache, Conda, Coursier, Ivy, Hex, Mix, Cabal, Stack, Zig, Vagrant, Electron, electron-builder, Composer, RubyGems, Bundler and the JetBrains IDEs, also when most of them were moved. Thanks to @mbogdanov! (#148 to #156, #158, #159, #272, #234 to #236, #239 to #244, #249)
- Nine more agents, 43 agents and tools in total: Rovo Dev CLI, gptme, Letta Code, Claude Squad, Superset, Sculptor, Nimbalyst, Emdash and Tabnine. Thanks to @mbogdanov! (#120, #126 to #133, #266, #276 to #283)
- Jujutsu (jj) workspaces are listed in `scan` with their repository and size, and are never planned for cleanup. Thanks to @148x! (#190, #274)
- Build folders of 14 more ecosystems are recognized: Terraform, Composer, Elixir `deps`, Dune, Erlang, Gleam, sbt, shadow-cljs, PlatformIO, AWS SAM, Jekyll, Gatsby, Carthage and .NET `bin`. Names that people also use for their own files count only next to their marker and inside git, and a `.terraform` with your workspace choice is kept. Thanks to @mbogdanov! (#134 to #147, #250 to #263)
- Sizes in GB accept decimals: `fit --need 0.5`, `fit --min-free-gb`, `plan --free` and `check --min-free-gb`, and `need_gb` and `free_gb` over MCP. Thanks to @moaedsamer! (#167, #203)
- `check --strict` exits 1 on a warning, so a CI job can stop before the disk is full. Thanks to @148x! (#171, #205)
- `scan --markdown` prints the report as Markdown tables to paste in an issue or chat, with the home folder shown as `~`. Thanks to @148x! (#178, #206)
- `config set <key> <value>` changes one setting and keeps your comments and every other line. Thanks to @148x! (#175, #207)

### Docs and safety

- The README in seven more languages: [French](docs/README.fr.md), [German](docs/README.de.md), [Dutch](docs/README.nl.md), [Brazilian Portuguese](docs/README.pt-BR.md), [Simplified Chinese](docs/README.zh-CN.md), [Japanese](docs/README.ja.md) and [Korean](docs/README.ko.md). Thanks to @mbogdanov! (#160 to #166, #220, #228, #233, #238, #245, #247, #248)
- New guides: [my disk is full](docs/full-disk.md), [build servers and containers](docs/servers.md), and Cline in [connect your agent](docs/clients.md). Thanks to @mbogdanov! (#201, #200, #202, #215, #213, #218)
- Release files carry a build attestation: `gh attestation verify <file> --repo laaielichter/Agentdisk` proves that this repository built them. Thanks to @mbogdanov! (#199, #216)
- The JSON and TOML readers are tested with thousands of random inputs. Thanks to @mbogdanov! (#183, #217)

## 0.4.2

- Started with `npx @laaielichter/agentdisk`, on the command line or as an MCP server, agentdisk now shows commands that work there: `npx @laaielichter/agentdisk apply <plan-id>` instead of `agentdisk apply <plan-id>`, which does not exist without an install.
- When the Claude Code plugin finds no `agentdisk` program, it now also names the npm command that installs it.
- New versions are listed in the [MCP Registry](https://registry.modelcontextprotocol.io) by themselves, as `io.github.laaielichter/agentdisk`.
- Free space is found when the name of a drive or its folder has a space in it, as network shares on macOS do. Thanks to @148x! (#179, #204)
- The package caches of vcpkg and Conan 2 are recognized and kept, also when they were moved. Thanks to @youssef061204! (#157, #197)

## 0.4.1

- agentdisk is on npm as `@laaielichter/agentdisk`: `npx @laaielichter/agentdisk scan` runs it without installing, and `npx -y @laaielichter/agentdisk mcp` starts the MCP server. The command is still `agentdisk`. npm does not accept the short name, because it looks too much like another package.

## 0.4.0

### For agents

- New: `agentdisk fit [repo] --worktrees N --need GB` (MCP tool `agentdisk_fit`) says if new worktrees, a big install or a build still fit, how many worktrees there is room for and how much to free first. It counts the checkout plus the dependency and build folders the repository has now. Exit code 0 it fits, 1 it does not.
- New: `plan --free <GB>` (MCP `free_gb`) plans only what is needed to free that much, the cheapest to rebuild first, on the drive you name with `--at`. The plan says when it cannot reach the goal, and that the space comes back after `purge`.
- 14 more agents and tools, 34 in total: Factory Droid, Google Antigravity, Qwen Code, Kimi Code, goose, Kilo Code, Continue, Crush, OpenHands, Mistral Vibe, OpenClaw, Hermes Agent, Conductor and Vibe Kanban. Their paths come from their documentation or source code; tell us when one is different on your system.
- MCP answers are short by default: `agentdisk_scan` shows the 20 biggest rows (`limit`, `min_mb`), and `json: true` works on scan, plan, size, check and fit too. On the command line: `scan --top N --min-mb N`.
- `check` also looks at the drive you work on, not only the home drive (`--path`, JSON `other_drives`).

### Install

- One command installs the release binary without root or Rust: `scripts/install.sh` for Linux and macOS, `scripts/install.ps1` for Windows. Both check the SHA-256 first.
- New static Linux binaries for x86-64 and ARM64. They also run on Alpine and on distributions with an older glibc.
- Every release now carries an npm package with the binaries for all systems: no dependencies, no install script, no download.
- The Claude Code plugin says so when the `agentdisk` program is missing, instead of staying silent.

### Reports and cleanup

- `scan --compare <file>` shows what grew or shrank since a saved `scan --json`. Thanks to @ViktorBystrov72! (#18, #92)
- `keep` in `config.toml` lists folders that stay visible in scans and out of every cleanup. Thanks to @ViktorBystrov72! (#17, #91)
- `scan` and `plan` show full paths when their output is piped or redirected, and with `--full-paths` in a terminal. Thanks to @ViktorBystrov72! (#49, #97)
- `advise` and `explain` know 23 shared caches on every system instead of 9, plus Homebrew, CocoaPods and Xcode folders on macOS, each with the tool's own cleanup command.
- 18 more build folders, among them `.nx`, `.output`, `.docusaurus`, `.nox`, `.pixi`, `cdk.out`, Swift `.build`, `Pods`, `DerivedData`, CMake, Elixir and Haskell output. The [full list](docs/build-folders.md) has the marker each one needs.

### Fixes

- Worktrees one folder deeper, like Codex's `~/.codex/worktrees/<id>/<repo>`, were counted twice, once as an orphan. They are now listed once.
- Safety: when agentdisk was started from a git hook, `GIT_DIR` and similar variables could make its git checks look at another repository. It now ignores them.

### Also in this release

- `apply <id> --only 1,3` and `--skip 2` move only the chosen items of a plan. `plan` shows an item number column and `plan --json` a `number` field; quarantine entries keep the item's original plan position, so the rest of a plan can be applied later. Unknown numbers, and `--only` together with `--skip`, exit 2 before anything is checked or moved, and so does a selection that would also move an excluded item inside a selected folder. Thanks to @ViktorBystrov72! (#16, #88)
- `restore <id> --dry-run` and `--json`: the preview checks every quarantined item with the same checks the real restore uses and writes nothing; `--json` lists each item as `restored`, `would_restore` or `skipped` with the reason. Without the flags nothing changes. Thanks to @ViktorBystrov72! (#24, #93)
- `agentdisk help <command>`, `--help <command>` and `-h <command>` print that command's usage; an unknown topic and anything after `--version` exit 2. Thanks to @ViktorBystrov72! (#95, #96)
- The Pi and OpenCode adapters are checked on macOS: Pi's sessions folder is documented and its global extensions folder is reported as protected; OpenCode's data and log folders are documented and its global configuration folder is protected on macOS and Linux. Six adapters still wait for someone who has the tool (#51). Thanks to @ViktorBystrov72! (#51, #98, #99)
- Config and adapter TOML files now ignore one leading UTF-8 byte order mark so their first key loads correctly. Thanks to @dannyward630! (#25, #39)
- Adapter files are rejected when a path has a `platforms` value other than `windows`, `macos` or `linux`, or has `kind = "worktree"` without a `marker`. Before, such a path was silently never found, or its worktrees were shown as `git`.
- New: `agentdisk plans [--json]` lists the saved cleanup plans, newest first, with what each would free and whether it is empty, not applied, applied, restored or purged. A plan file that cannot be read is listed as unreadable. Read-only. Thanks to @ariktadas144! (#31, #37)
- `size` and `explain` with several folders: `--json` now prints one JSON array in the order given instead of one object per line, and a folder that cannot be read is reported (`{"path", "error"}` in JSON, stderr in text) without stopping the others. The exit code is 1 if any folder failed. One folder behaves as before. Thanks to @ariktadas144! (#30, #41)
- `purge --older-than` and `check --min-free-gb` no longer overflow on huge numbers: a release build used to wrap `--older-than 144115188075855872` to 0 days and list items moved today for permanent deletion, and a debug build panicked. Both now saturate, so a huge age lists nothing and a huge free-space threshold always warns. Thanks to @ViktorBystrov72! (#45, #54)
- MCP: `projects` that is not a list of strings, and `worktree_days` / `build_days` that are not whole numbers of 0 or more, are tool errors (`isError: true`) that name the argument, instead of being dropped for the defaults. Missing arguments still use the defaults. Thanks to @ViktorBystrov72! (#46, #55)
- `purge --plan <id>` names the plan and exits 1 when nothing is in its quarantine, like `restore`. When the plan's items are too young, it says how many wait and how to delete them now (`--older-than 0`). Unscoped `purge` prints what it did before. Thanks to @ViktorBystrov72! (#44, #60)
- A closed output pipe, such as `agentdisk adapters | head -1`, now stops quietly with exit status 0 instead of panicking. Other write errors are still reported as `error: ...` with exit 2. Thanks to @ViktorBystrov72! (#48, #61)
- `scan`, `plan` and the other scanning commands now warn `project path is not a folder: <path>` when a `-p` / `projects` entry is a file instead of a folder; before, it gave no warning at all. Missing folders still give `project folder not found`. Thanks to @ViktorBystrov72! (#42, #62)
- `scan`, `advise`, `plan`, `purge`, `check`, `plans`, `adapters` and `config` refuse a loose argument they do not take with exit 2, before anything is scanned or written: `scan demo` used to scan no projects, `plan demo` saved an empty plan and `purge <id>` listed every plan. `scan`, `advise` and `plan` suggest `-p <folder>`, `purge` suggests `--plan <id>`. Thanks to @ViktorBystrov72! (#43, #63)
- `plan` keeps the scan's warnings: a missing or unreadable project folder no longer turns into an apparently clean empty plan. The text says "Nothing to clean, but the scan had warnings." and lists them, and JSON plans have a `warnings` array (`schema_version` stays 1; older saved plans still load). Thanks to @ViktorBystrov72! (#27, #64)
- `config.toml` warns instead of silently using the default when a known setting has a wrong value (`worktree_days = -3`, `build_days = "soon"`, `projects = 5`), when a folder list has entries that are not text, and when settings sit under a `[section]` header. A single string for `projects` or `adapters` is still read as one folder. Thanks to @ViktorBystrov72! (#29, #65)
- Dart and Flutter `.dart_tool` folders next to `pubspec.yaml` are recognized as build folders of ecosystem `dart` (rebuild: `dart pub get / flutter pub get`) and planned under the usual rules. Thanks to @ViktorBystrov72! (#28, #69)
- `check` uses the adapter folders, `min_free_gb` and `max_worktrees` from `config.toml`, so a configured setting is no longer ignored by the fast CLI and MCP checks. An explicit flag still wins, and both limits still default to 20. Thanks to @ViktorBystrov72! (#12, #70)
- The scan report's summary totals, its JSON summary fields and the 40-row build-folder limit are now covered by tests. Thanks to @dannyward630! (#8, #72)
- Every build-folder rule and marker is documented in one reference, and a test keeps that page in step with the code. Thanks to @dannyward630! (#6, #74)
- Test coverage for `advise`, `compact`, `config --init` and `quarantine` through the binary: the text and JSON output, refusals, dry runs and empty or populated quarantines are checked. Test-only. Thanks to @dannyward630! (#47, #76)
- The README has a Spanish translation next to the English one, with a language switcher at the top of the English README; commands, flags and code blocks are unchanged. Thanks to @dannyward630! (#34, #77)
- `explain` agrees with `plan` on agent caches: a regenerable cache nested inside another adapter folder is reported as `keep` and named after the outer folder, and so is a cache with no reclaimable bytes. Thanks to @ViktorBystrov72! (#13, #78)
- `adapters --help`, `config --help` and `mcp --help` now print their usage and exit 0 instead of running the command (`mcp --help` used to start the stdio server); `mcp` rejects an unknown option with exit 2, and `advise --help` lists `--depth`, `--threads`, `--adapters` and `--no-agents`. Thanks to @Golden007-prog! (#9, #59)
- Maven `target` folders next to a `pom.xml` file are recognized as build folders of ecosystem `maven` (rebuild: `mvn package`). They are only planned when Git confirms they are ignored; Rust `target` folders keep their Cargo advice. Thanks to @ViktorBystrov72! (#4, #83)
- MCP: `agentdisk_explain` and `agentdisk_advise` take an optional `json: true` and then return the same JSON as `explain --json` and `advise --json`, including the explain `verdict` and each advice's `saving_bytes`. Without it the text output is unchanged. Thanks to @ViktorBystrov72! (#11, #85)
- `apply latest` now picks the plan file that was written last, even when two plans were made on the same day (it used to sort plan ids, so the hash decided). `restore latest` is refused with a pointer to `agentdisk quarantine` instead of looking for a plan called `latest`. Thanks to @ViktorBystrov72! (#26, #86)
- New: [docs/json.md](docs/json.md) documents the `--json` output of `scan`, `advise`, `check`, `size`, `explain`, `plan`, `plans` and `adapters`, and a test keeps it in step with the code. `check`, `size` and `explain` objects now start with `"schema_version": 1`; `advise` and `adapters` stay top-level arrays, with `schema_version` on each record. Thanks to @ViktorBystrov72! (#32, #87)
- New: `scripts/sample-projects.sh` (macOS and Linux) builds a throwaway sample workspace with old and recent build folders and two worktrees, and prints the commands to try `scan`, `plan`, `explain`, `apply` and `restore` on it with an isolated home. Thanks to @ViktorBystrov72! (#33, #89)
- New adapter: Playwright's shared browser downloads (`~/.cache/ms-playwright`, `~/Library/Caches/ms-playwright`, `%LOCALAPPDATA%\ms-playwright`, or `PLAYWRIGHT_BROWSERS_PATH`) are reported as class `download` and never planned. A build folder, worktree or cache that contains a tool download is skipped by `plan`, `apply` and `explain`. Thanks to @ViktorBystrov72! (#5, #90)
- New: `agentdisk plans --prune [--older-than DAYS] [--dry-run]` removes saved plan files nobody needs: empty, restored and purged plans, and never-applied plans older than 30 days (or DAYS). An applied plan, an unreadable file and a plan whose quarantine journal cannot be read in full are kept; the quarantine and the journals are never touched. CLI only. Thanks to @Beehtrix! (#50, #94)

## 0.3.1

### Security

- `apply` checks agent caches again right before moving them, as it already did for worktrees and build folders. A cache is skipped when its agent is running, when a program uses the folder, or when it is no longer a plain folder that its adapter lists as regenerable. Before, these checks ran only when the plan was made.
- `restore` and `purge` accept only real plan ids, and only touch entries inside that plan's quarantine folder. Any other path in a quarantine journal is left alone and reported. The `purge` confirmation now lists the quarantine paths it will delete.

## 0.3.0

- New adapter: ReversePort. Its tool output, lookup cache, extracted files and reports are regenerable; port plans, blueprints, dossiers and scenes are user data; proof cases, feedback and the engine's state are never touched. Honors `REVERSEPORT_HOME`.
- Releases with binaries for Windows, macOS and Linux are made automatically when a new version in `Cargo.toml` reaches `main` (or when a version tag is pushed); the README points to the downloads.

## 0.2.1

- `advise` now explains big agent history and model folders (1 GB and up): how much is already compressed, whether `agentdisk compact` can help, the tool's own cleanup command, and which environment variable moves the folder to another drive.
- Model and download folders never get compression advice (weights barely compress).
- Fixes for lints from newer clippy versions.
- Consistent path separators in virtual disk advice on Windows.

## 0.2.0

- New: `agentdisk explain <dir>` (and MCP tool `agentdisk_explain`) says what a folder is, which agent or tool made it, and whether a cleanup plan would include it, and why.
- New: `advise` reports Docker Desktop and WSL virtual disks and how to shrink them.
- New adapters: Godot export templates and editor cache, Hugging Face cache, LM Studio models (18 in total).
- New data class `download` for re-downloadable tool files; never planned for cleanup.
- Running programs are matched by name prefix too (for example `godot_v4.3-stable_win64.exe`).
- Windows: volume and free-space calls use plain paths instead of `\\?\` paths; git always receives plain paths.
- `agentdisk adapters` shows only the paths that apply to your system.
- Local check scripts: `scripts/check.ps1` (Windows) and `scripts/check.sh`; `scripts/install.ps1` builds and installs from source.
- CI and release workflows can be started by hand.
- Minimum Rust version is now 1.82.

## 0.1.0

- `scan`, `size`, `advise`, `check`, `adapters`, `config`.
- Safe cleanup: `plan`, `apply`, `restore`, `purge`, `quarantine`, with git-aware checks and a quarantine journal.
- `compact` for Windows WOF compression of read-mostly folders.
- MCP server (`agentdisk mcp`) with read-only tools plus `agentdisk_plan`.
- Claude Code plugin and marketplace, Gemini CLI extension, client setup docs.
- 15 agent adapters.
