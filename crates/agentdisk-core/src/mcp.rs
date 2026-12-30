//! MCP server over stdio (newline-delimited JSON-RPC 2.0).
//!
//! Tools are read-only, except `agentdisk_plan`, which writes a plan file.
//! There is deliberately **no** tool to apply, restore, purge or compact:
//! an AI agent can never approve its own deletion. A human runs
//! `agentdisk apply <id>` in a terminal and types a code.

use crate::advise;
use crate::check;
use crate::cleanup::{self, PlanOptions};
use crate::config;
use crate::explain;
use crate::fit::{self, FitOptions, GIB};
use crate::json::{self, Value};
use crate::scan::{self, ScanOptions, View};
use crate::size::{self, human};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

const PROTOCOLS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

fn projects_schema() -> Value {
    Value::obj(vec![
        ("type", "array".into()),
        ("items", Value::obj(vec![("type", "string".into())])),
        (
            "description",
            "Folders with repositories to scan. Defaults to `projects` in agentdisk's config.toml."
                .into(),
        ),
    ])
}

fn tool(name: &str, title: &str, desc: &str, props: Vec<(&str, Value)>, read_only: bool) -> Value {
    Value::obj(vec![
        ("name", name.into()),
        ("title", title.into()),
        ("description", desc.into()),
        (
            "inputSchema",
            Value::obj(vec![
                ("type", "object".into()),
                ("properties", Value::obj(props)),
                ("additionalProperties", false.into()),
            ]),
        ),
        (
            "annotations",
            Value::obj(vec![
                ("readOnlyHint", read_only.into()),
                ("destructiveHint", false.into()),
                ("idempotentHint", true.into()),
                ("openWorldHint", false.into()),
            ]),
        ),
    ])
}

pub fn tools() -> Value {
    let json = || {
        (
            "json",
            Value::obj(vec![
                ("type", "boolean".into()),
                (
                    "description",
                    "Return JSON (sizes in bytes) instead of text.".into(),
                ),
            ]),
        )
    };
    let text = |d: &str| Value::obj(vec![("type", "string".into()), ("description", d.into())]);
    let num = |d: &str| {
        Value::obj(vec![
            ("type", "integer".into()),
            ("minimum", 0u64.into()),
            ("description", d.into()),
        ])
    };
    Value::Arr(vec![
        tool(
            "agentdisk_scan",
            "Scan agent disk use",
            "Show how much disk space AI coding agents use: agent data (transcripts, checkpoints, caches), git worktrees, and dependency/build folders. Read-only.",
            vec![
                ("projects", projects_schema()),
                ("limit", num("Rows per list, biggest first (default 20; 0 = all). The summary always counts everything.")),
                ("min_mb", num("Leave out rows smaller than this many MiB (default 0).")),
                json(),
            ],
            true,
        ),
        tool(
            "agentdisk_fit",
            "Will it still fit?",
            "Before you create git worktrees, install dependencies or start a big build: estimate what it costs on disk and say if it fits. Counts the checkout plus the dependency and build folders the repository has now. Answers yes or no, how many worktrees there is room for, and how much to free first. Read-only.",
            vec![
                ("path", text("A folder in the repository (default: the current folder).")),
                ("worktrees", num("How many new worktrees (default 1; 0 to check only need_gb).")),
                ("need_gb", num("Extra space the work needs, in GiB (default 0).")),
                ("at", text("Where they will be created, when that is another drive than the repository.")),
                json(),
            ],
            true,
        ),
        tool(
            "agentdisk_size",
            "Measure a folder",
            "Measure one folder: logical size, size on disk, and how much deleting it would really free (hardlinks counted once). Read-only.",
            vec![("path", text("The folder.")), json()],
            true,
        ),
        tool(
            "agentdisk_explain",
            "Explain a folder",
            "Say what a folder is (agent data, git worktree, build folder), which agent or tool made it, and whether a cleanup plan would include it and why. Read-only.",
            vec![("path", text("The folder.")), json()],
            true,
        ),
        tool(
            "agentdisk_advise",
            "Disk saving advice",
            "Suggest ways to need less space: shared package stores (pnpm, uv), duplicate dependency trees across worktrees, cache cleanup commands, agent settings. Read-only; runs nothing.",
            vec![("projects", projects_schema()), json()],
            true,
        ),
        tool(
            "agentdisk_plan",
            "Make a cleanup plan",
            "Make a cleanup plan and save it. With free_gb it plans only what is needed to free that much, the cheapest to rebuild first. Nothing is moved or deleted. Only a human can apply it, in a terminal, with the apply command that the plan shows and a confirmation code. Tell the user that command; never try to run it yourself.",
            vec![
                ("projects", projects_schema()),
                ("free_gb", num("Free this many GiB and leave the rest alone (default: plan everything that is safe).")),
                ("worktree_days", num("Minimum idle days for worktrees (default 7).")),
                ("build_days", num("Minimum idle days for build folders (default 14).")),
                json(),
            ],
            false,
        ),
        tool(
            "agentdisk_check",
            "Quick disk check",
            "Fast check of free space (home drive and the drive of the current folder) and number of agent worktrees. Uses adapter folders and warning limits from config.toml. Use it at the start of work; use agentdisk_fit to know if new worktrees fit.",
            vec![json()],
            true,
        ),
        tool(
            "agentdisk_quarantine",
            "List quarantine",
            "List items moved to quarantine by earlier cleanups, with their plan ids. Read-only.",
            vec![],
            true,
        ),
    ])
}

fn projects_arg(args: &Value, cfg: &config::Config) -> Result<Vec<PathBuf>, String> {
    let expected = "'projects' must be a list of folder paths, for example [\"/home/me/code\"]";
    match args.get("projects") {
        None => Ok(cfg.projects.clone()),
        Some(value) => value
            .as_arr()
            .ok_or(expected)?
            .iter()
            .map(|v| {
                v.as_str()
                    .map(PathBuf::from)
                    .ok_or_else(|| expected.to_string())
            })
            .collect(),
    }
}

fn days_arg(args: &Value, name: &str, default: u64) -> Result<u64, String> {
    let Some(value) = args.get(name) else {
        return Ok(default);
    };
    // as_u64 truncates fractions, so check that the number is whole first.
    value
        .as_f64()
        .filter(|n| n.fract() == 0.0)
        .and_then(|_| value.as_u64())
        .ok_or_else(|| format!("'{name}' must be a whole number of days (0 or more)"))
}

/// A whole number of 0 or more; `None` when missing.
fn number_arg(args: &Value, name: &str) -> Result<Option<u64>, String> {
    let Some(value) = args.get(name) else {
        return Ok(None);
    };
    value
        .as_f64()
        .filter(|n| n.fract() == 0.0)
        .and_then(|_| value.as_u64())
        .map(Some)
        .ok_or_else(|| format!("'{name}' must be a whole number (0 or more)"))
}

fn path_arg(args: &Value, name: &str) -> Result<Option<PathBuf>, String> {
    match args.get(name) {
        None => Ok(None),
        Some(value) => value
            .as_str()
            .map(|s| Some(PathBuf::from(s)))
            .ok_or_else(|| format!("'{name}' must be a folder path")),
    }
}

/// Rows per list when the agent does not ask for a number. A long report costs
/// an agent its context and hides the few rows that matter.
const DEFAULT_ROWS: u64 = 20;

fn json_requested(args: &Value) -> Result<bool, String> {
    match args.get("json") {
        None => Ok(false),
        Some(value) => value
            .as_bool()
            .ok_or_else(|| "'json' must be a boolean".into()),
    }
}

/// Run one tool. `Err` = tool error shown to the model.
pub fn call(name: &str, args: &Value) -> Result<String, String> {
    let cfg = config::load();
    let scan_opts = |args: &Value| -> Result<ScanOptions, String> {
        Ok(ScanOptions {
            projects: projects_arg(args, &cfg)?,
            adapter_dirs: cfg.adapters.clone(),
            max_depth: cfg.max_depth,
            ..ScanOptions::default()
        })
    };
    match name {
        "agentdisk_scan" => {
            let json = json_requested(args)?;
            let limit = number_arg(args, "limit")?.unwrap_or(DEFAULT_ROWS);
            let view = View {
                limit: Some(match limit {
                    0 => usize::MAX,
                    n => usize::try_from(n).unwrap_or(usize::MAX),
                }),
                min_bytes: number_arg(args, "min_mb")?
                    .unwrap_or(0)
                    .saturating_mul(1024 * 1024),
                full_paths: true,
            };
            let r = scan::run(&scan_opts(args)?);
            Ok(if json {
                scan::to_json_view(&r, &view).pretty()
            } else {
                scan::render_view(&r, &view)
            })
        }
        "agentdisk_fit" => {
            let json = json_requested(args)?;
            let f = fit::run(&FitOptions {
                repo: path_arg(args, "path")?.unwrap_or_else(|| PathBuf::from(".")),
                copies: number_arg(args, "worktrees")?.unwrap_or(1),
                extra_bytes: number_arg(args, "need_gb")?
                    .unwrap_or(0)
                    .saturating_mul(GIB),
                at: path_arg(args, "at")?,
                keep_free_bytes: cfg.min_free_gb.saturating_mul(GIB),
                max_depth: cfg.max_depth,
                threads: size::default_threads(),
            })?;
            Ok(if json {
                fit::to_json(&f).pretty()
            } else {
                fit::render(&f)
            })
        }
        "agentdisk_size" => {
            let p = args
                .get("path")
                .and_then(Value::as_str)
                .ok_or("missing 'path'")?;
            let t = size::measure(std::path::Path::new(p), size::default_threads())
                .map_err(|e| format!("{p}: {e}"))?;
            if json_requested(args)? {
                return Ok(size::to_json(p, &t).to_string());
            }
            Ok(format!(
                "{p}\nfiles: {}  folders: {}\nsize: {}\non disk: {}\nfreed if deleted: {}\n",
                t.files,
                t.dirs,
                human(t.logical_bytes),
                human(t.allocated_bytes),
                human(t.reclaimable_bytes)
            ))
        }
        "agentdisk_explain" => {
            let p = args
                .get("path")
                .and_then(Value::as_str)
                .ok_or("missing 'path'")?;
            let json = json_requested(args)?;
            let e = explain::explain(std::path::Path::new(p))?;
            Ok(if json {
                explain::to_json(&e).to_string()
            } else {
                explain::render(&e)
            })
        }
        "agentdisk_advise" => {
            let json = json_requested(args)?;
            let r = scan::run(&scan_opts(args)?);
            let advice = advise::advise(&r);
            Ok(if json {
                advise::to_json(&advice).pretty()
            } else {
                advise::render(&advice)
            })
        }
        "agentdisk_plan" => {
            let json = json_requested(args)?;
            let opts = PlanOptions {
                free_bytes: number_arg(args, "free_gb")?.map(|gb| gb.saturating_mul(GIB)),
                scan: scan_opts(args)?,
                worktree_days: days_arg(args, "worktree_days", cfg.worktree_days)?,
                build_days: days_arg(args, "build_days", cfg.build_days)?,
                ..PlanOptions::default()
            };
            let (plan, _) = cleanup::plan_now(&opts);
            let path = cleanup::save(&plan).map_err(|e| format!("could not save plan: {e}"))?;
            if json {
                return Ok(cleanup::plan_to_json(&plan).pretty());
            }
            Ok(cleanup::render_plan_with_paths(&plan, Some(&path), true)
                + "\nNOTE FOR THE AGENT: you cannot apply this plan. Show the user the command above; they run it themselves.\n")
        }
        "agentdisk_check" => {
            let json = json_requested(args)?;
            let h = check::run(
                cfg.min_free_gb,
                cfg.max_worktrees,
                &cfg.adapters,
                &[PathBuf::from(".")],
            );
            Ok(if json {
                check::to_json(&h).to_string()
            } else {
                check::render(&h)
            })
        }
        "agentdisk_quarantine" => Ok(cleanup::render_quarantine()),
        other => Err(format!("unknown tool '{other}'")),
    }
}

fn response(id: &Value, result: Value) -> Value {
    Value::obj(vec![
        ("jsonrpc", "2.0".into()),
        ("id", id.clone()),
        ("result", result),
    ])
}

fn error(id: &Value, code: i64, msg: &str) -> Value {
    Value::obj(vec![
        ("jsonrpc", "2.0".into()),
        ("id", id.clone()),
        (
            "error",
            Value::obj(vec![
                ("code", (code as f64).into()),
                ("message", msg.into()),
            ]),
        ),
    ])
}

fn progress_event(token: &Value, progress: u64, message: String) -> Value {
    Value::obj(vec![
        ("jsonrpc", "2.0".into()),
        ("method", "notifications/progress".into()),
        (
            "params",
            Value::obj(vec![
                ("progressToken", token.clone()),
                ("progress", progress.into()),
                ("message", message.into()),
            ]),
        ),
    ])
}

/// Handle one message. `None` for notifications.
pub fn handle(msg: &Value) -> Option<Value> {
    handle_events(msg, &mut Vec::new())
}

/// Handle one message and collect any notifications (progress) to send before
/// the reply. Progress goes out only when the client asked with `progressToken`.
pub fn handle_events(msg: &Value, events: &mut Vec<Value>) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::obj(vec![]));
    Some(match method {
        "initialize" => {
            let asked = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("");
            let version = if PROTOCOLS.contains(&asked) {
                asked
            } else {
                PROTOCOLS[1]
            };
            response(
                &id,
                Value::obj(vec![
                    ("protocolVersion", version.into()),
                    ("capabilities", Value::obj(vec![("tools", Value::obj(vec![]))])),
                    (
                        "serverInfo",
                        Value::obj(vec![
                            ("name", "agentdisk".into()),
                            ("title", "agentdisk".into()),
                            ("version", crate::VERSION.into()),
                        ]),
                    ),
                    (
                        "instructions",
                        "agentdisk reports disk space used by AI coding agents. Call agentdisk_fit before creating worktrees, large installs or big builds; if it does not fit, make a plan with agentdisk_plan and free_gb and show the user its apply command. You may make a cleanup plan, but only the human can apply it."
                            .into(),
                    ),
                ]),
            )
        }
        "ping" => response(&id, Value::obj(vec![])),
        "tools/list" => response(&id, Value::obj(vec![("tools", tools())])),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or(Value::obj(vec![]));
            if !tools()
                .as_arr()
                .unwrap_or(&[])
                .iter()
                .any(|t| t.get("name").and_then(Value::as_str) == Some(name))
            {
                return Some(error(&id, -32602, &format!("unknown tool '{name}'")));
            }
            let token = params
                .get("_meta")
                .and_then(|m| m.get("progressToken"))
                .cloned()
                .filter(|t| !matches!(t, Value::Null));
            if let Some(t) = &token {
                events.push(progress_event(t, 0, format!("running {name}")));
            }
            let (text, is_error) = match call(name, &args) {
                Ok(t) => (t, false),
                Err(e) => (e, true),
            };
            if let Some(t) = &token {
                events.push(progress_event(t, 1, format!("finished {name}")));
            }
            response(
                &id,
                Value::obj(vec![
                    (
                        "content",
                        Value::Arr(vec![Value::obj(vec![
                            ("type", "text".into()),
                            ("text", text.into()),
                        ])]),
                    ),
                    ("isError", is_error.into()),
                ]),
            )
        }
        _ => error(&id, -32601, &format!("method not found: {method}")),
    })
}

/// Serve on stdin/stdout until stdin closes. Logs go to stderr only.
pub fn serve() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let mut events: Vec<Value> = Vec::new();
        let reply = match json::parse(&line) {
            Ok(Value::Arr(batch)) => {
                let replies: Vec<Value> = batch
                    .iter()
                    .filter_map(|m| handle_events(m, &mut events))
                    .collect();
                (!replies.is_empty()).then_some(Value::Arr(replies))
            }
            Ok(msg) => handle_events(&msg, &mut events),
            Err(e) => Some(error(&Value::Null, -32700, &format!("parse error: {e}"))),
        };
        for ev in events {
            writeln!(stdout, "{ev}")?;
        }
        if let Some(r) = reply {
            writeln!(stdout, "{r}")?;
        }
        stdout.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_projects_rejects_wrong_types() {
        let cfg = config::Config::default();
        for value in [
            Value::Null,
            "demo".into(),
            true.into(),
            5u64.into(),
            Value::obj(vec![]),
            Value::Arr(vec!["demo".into(), 5u64.into()]),
            Value::Arr(vec![Value::Null]),
        ] {
            let error = projects_arg(&Value::obj(vec![("projects", value)]), &cfg).unwrap_err();
            assert_eq!(
                error,
                "'projects' must be a list of folder paths, for example [\"/home/me/code\"]"
            );
        }
    }

    #[test]
    fn mcp_days_rejects_wrong_types() {
        for name in ["worktree_days", "build_days"] {
            for value in [
                Value::Null,
                "0".into(),
                false.into(),
                Value::Num(-1.0),
                Value::Num(0.5),
                Value::Arr(vec![]),
                Value::obj(vec![]),
            ] {
                let error = days_arg(&Value::obj(vec![(name, value)]), name, 14).unwrap_err();
                assert_eq!(
                    error,
                    format!("'{name}' must be a whole number of days (0 or more)")
                );
            }
        }
    }

    #[test]
    fn mcp_optional_arguments_keep_defaults_and_valid_values() {
        let cfg = config::Config {
            projects: vec![PathBuf::from("configured")],
            ..config::Config::default()
        };
        assert_eq!(
            projects_arg(&Value::obj(vec![]), &cfg).unwrap(),
            cfg.projects
        );
        assert_eq!(
            projects_arg(&Value::obj(vec![("projects", Value::Arr(vec![]))]), &cfg).unwrap(),
            Vec::<PathBuf>::new()
        );
        assert_eq!(
            projects_arg(
                &Value::obj(vec![(
                    "projects",
                    Value::Arr(vec!["demo".into(), "another".into()])
                )]),
                &cfg
            )
            .unwrap(),
            vec![PathBuf::from("demo"), PathBuf::from("another")]
        );
        for name in ["worktree_days", "build_days"] {
            assert_eq!(days_arg(&Value::obj(vec![]), name, 14).unwrap(), 14);
            for days in [0, 7, 14] {
                assert_eq!(
                    days_arg(&Value::obj(vec![(name, Value::Num(days as f64))]), name, 14).unwrap(),
                    days
                );
            }
        }
    }

    #[test]
    fn initialize_and_list() {
        let init = json::parse(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#).unwrap();
        let r = handle(&init).unwrap();
        assert_eq!(
            r.get("result")
                .unwrap()
                .get("protocolVersion")
                .unwrap()
                .as_str(),
            Some("2025-06-18")
        );
        let notif =
            json::parse(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).unwrap();
        assert!(handle(&notif).is_none());
        let list = json::parse(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#).unwrap();
        let r = handle(&list).unwrap();
        let names: Vec<String> = r
            .get("result")
            .unwrap()
            .get("tools")
            .unwrap()
            .as_arr()
            .unwrap()
            .iter()
            .map(|t| t.get("name").unwrap().as_str().unwrap().to_string())
            .collect();
        assert!(names.contains(&"agentdisk_scan".to_string()));
        for forbidden in ["apply", "restore", "purge", "compact", "delete"] {
            assert!(
                names.iter().all(|n| !n.contains(forbidden)),
                "MCP must not expose {forbidden}"
            );
        }
    }

    #[test]
    fn progress_only_when_asked_and_before_the_answer() {
        let with = json::parse(
            r#"{"jsonrpc":"2.0","id":20,"method":"tools/call","params":{"name":"agentdisk_check","arguments":{},"_meta":{"progressToken":"tok-1"}}}"#,
        )
        .unwrap();
        let mut events = Vec::new();
        let reply = handle_events(&with, &mut events).unwrap();
        assert!(reply.get("result").is_some());
        assert!(!events.is_empty());
        let mut last = 0;
        for ev in &events {
            assert_eq!(
                ev.get("method").and_then(Value::as_str),
                Some("notifications/progress")
            );
            let p = ev.get("params").unwrap();
            assert_eq!(p.get("progressToken").unwrap().as_str(), Some("tok-1"));
            let n = p.get("progress").unwrap().as_u64().unwrap();
            assert!(n >= last, "progress values must only go up");
            last = n;
        }

        let without = json::parse(
            r#"{"jsonrpc":"2.0","id":21,"method":"tools/call","params":{"name":"agentdisk_check","arguments":{}}}"#,
        )
        .unwrap();
        let mut events = Vec::new();
        let reply = handle_events(&without, &mut events).unwrap();
        assert!(reply.get("result").is_some());
        assert!(events.is_empty());
    }

    #[test]
    fn unknown_tool_and_method() {
        let m = json::parse(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"agentdisk_apply"}}"#,
        )
        .unwrap();
        assert!(handle(&m).unwrap().get("error").is_some());
        let m = json::parse(r#"{"jsonrpc":"2.0","id":4,"method":"nope"}"#).unwrap();
        assert!(handle(&m).unwrap().get("error").is_some());
    }

    #[test]
    fn size_tool_reports_error_for_missing_path() {
        let m = json::parse(r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"agentdisk_size","arguments":{"path":"/no/such/agentdisk"}}}"#).unwrap();
        let r = handle(&m).unwrap();
        assert_eq!(
            r.get("result").unwrap().get("isError").unwrap().as_bool(),
            Some(true)
        );
    }
}
