//! Shell completion scripts generated from one command table.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    None,
    Arg,
    Dir,
    File,
}

pub struct OptionSpec {
    pub long: &'static str,
    pub short: Option<&'static str>,
    pub value: ValueKind,
    pub help: &'static str,
}

const fn flag(long: &'static str, short: Option<&'static str>, help: &'static str) -> OptionSpec {
    OptionSpec {
        long,
        short,
        value: ValueKind::None,
        help,
    }
}

const fn takes(
    long: &'static str,
    short: Option<&'static str>,
    value: ValueKind,
    help: &'static str,
) -> OptionSpec {
    OptionSpec {
        long,
        short,
        value,
        help,
    }
}

pub struct CommandSpec {
    pub name: &'static str,
    pub summary: &'static str,
    pub options: &'static [OptionSpec],
}

const HELP: OptionSpec = flag("--help", Some("-h"), "Print help");

static COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "scan",
        summary: "What every agent left on disk",
        options: &[
            takes(
                "--projects",
                Some("-p"),
                ValueKind::Dir,
                "Folder with repositories",
            ),
            takes("--adapters", None, ValueKind::Dir, "Extra adapter folder"),
            takes("--threads", None, ValueKind::Arg, "Worker threads"),
            takes("--depth", None, ValueKind::Arg, "Maximum scan depth"),
            takes(
                "--compare",
                None,
                ValueKind::File,
                "Compare with a saved scan",
            ),
            takes("--top", None, ValueKind::Arg, "Show only the biggest rows"),
            takes(
                "--min-mb",
                None,
                ValueKind::None,
                "Hide rows smaller than this",
            ),
            flag("--json", None, "Machine-readable output"),
            flag("--no-agents", None, "Skip agent folders"),
            flag("--full-paths", None, "Show full paths"),
            HELP,
        ],
    },
    CommandSpec {
        name: "size",
        summary: "Measure one folder",
        options: &[
            takes("--threads", None, ValueKind::Arg, "Worker threads"),
            flag("--json", None, "Machine-readable output"),
            HELP,
        ],
    },
    CommandSpec {
        name: "explain",
        summary: "Explain what a folder is",
        options: &[flag("--json", None, "Machine-readable output"), HELP],
    },
    CommandSpec {
        name: "advise",
        summary: "Ways to need less space",
        options: &[
            takes(
                "--projects",
                Some("-p"),
                ValueKind::Dir,
                "Folder with repositories",
            ),
            takes("--adapters", None, ValueKind::Dir, "Extra adapter folder"),
            takes("--threads", None, ValueKind::Arg, "Worker threads"),
            takes("--depth", None, ValueKind::Arg, "Maximum scan depth"),
            flag("--json", None, "Machine-readable output"),
            flag("--no-agents", None, "Skip agent folders"),
            HELP,
        ],
    },
    CommandSpec {
        name: "fit",
        summary: "Will new worktrees or a build still fit?",
        options: &[
            takes("--worktrees", None, ValueKind::Arg, "Number of worktrees"),
            takes("--need", None, ValueKind::Arg, "Extra space needed in GB"),
            takes(
                "--at",
                None,
                ValueKind::Dir,
                "Where the files will be written",
            ),
            takes(
                "--min-free-gb",
                None,
                ValueKind::None,
                "Free space to keep in GB",
            ),
            takes("--depth", None, ValueKind::Arg, "Maximum scan depth"),
            takes("--threads", None, ValueKind::Arg, "Worker threads"),
            flag("--json", None, "Machine-readable output"),
            HELP,
        ],
    },
    CommandSpec {
        name: "check",
        summary: "Fast check of free space and worktrees",
        options: &[
            takes(
                "--min-free-gb",
                None,
                ValueKind::None,
                "Low space limit in GB",
            ),
            takes(
                "--max-worktrees",
                None,
                ValueKind::None,
                "Worktree count limit",
            ),
            takes(
                "--path",
                None,
                ValueKind::Dir,
                "Folder whose drive to check",
            ),
            flag("--json", None, "Machine-readable output"),
            flag("--quiet", None, "Print only warnings"),
            HELP,
        ],
    },
    CommandSpec {
        name: "adapters",
        summary: "List known agents and their data locations",
        options: &[
            takes("--adapters", None, ValueKind::Dir, "Extra adapter folder"),
            flag("--json", None, "Machine-readable output"),
            HELP,
        ],
    },
    CommandSpec {
        name: "plan",
        summary: "Make a cleanup plan",
        options: &[
            takes(
                "--projects",
                Some("-p"),
                ValueKind::Dir,
                "Folder with repositories",
            ),
            takes("--adapters", None, ValueKind::Dir, "Extra adapter folder"),
            takes("--threads", None, ValueKind::Arg, "Worker threads"),
            takes("--depth", None, ValueKind::Arg, "Maximum scan depth"),
            takes(
                "--worktree-days",
                None,
                ValueKind::None,
                "Days before a worktree is stale",
            ),
            takes(
                "--build-days",
                None,
                ValueKind::None,
                "Days before a build folder is stale",
            ),
            takes(
                "--free",
                None,
                ValueKind::None,
                "Plan enough to free this many GB",
            ),
            takes("--at", None, ValueKind::Dir, "Drive to free space on"),
            flag("--json", None, "Machine-readable output"),
            flag("--no-agents", None, "Skip agent folders"),
            flag("--no-worktrees", None, "Skip worktrees"),
            flag("--no-build", None, "Skip build folders"),
            flag("--no-agent-caches", None, "Skip agent caches"),
            flag("--full-paths", None, "Show full paths"),
            HELP,
        ],
    },
    CommandSpec {
        name: "plans",
        summary: "List or prune saved cleanup plans",
        options: &[
            flag("--json", None, "Machine-readable output"),
            flag("--prune", None, "Remove saved plans nobody needs"),
            takes(
                "--older-than",
                None,
                ValueKind::None,
                "Days before a plan is old",
            ),
            flag("--dry-run", None, "List what would be removed"),
            HELP,
        ],
    },
    CommandSpec {
        name: "quarantine",
        summary: "Show quarantined cleanup items",
        options: &[HELP],
    },
    CommandSpec {
        name: "apply",
        summary: "Move items from a plan to quarantine",
        options: &[
            takes(
                "--only",
                None,
                ValueKind::None,
                "Apply only these item numbers",
            ),
            takes("--skip", None, ValueKind::Arg, "Skip these item numbers"),
            flag("--dry-run", None, "Check without moving files"),
            HELP,
        ],
    },
    CommandSpec {
        name: "restore",
        summary: "Put quarantined items back",
        options: &[
            flag("--dry-run", None, "Check without moving files"),
            flag("--json", None, "Machine-readable output"),
            HELP,
        ],
    },
    CommandSpec {
        name: "purge",
        summary: "Delete quarantined items for good",
        options: &[
            takes(
                "--older-than",
                None,
                ValueKind::None,
                "Days to keep quarantined items",
            ),
            takes("--plan", None, ValueKind::Arg, "Purge only this plan"),
            flag("--dry-run", None, "List what would be deleted"),
            HELP,
        ],
    },
    CommandSpec {
        name: "compact",
        summary: "Compress a mostly-read folder",
        options: &[
            takes("--algo", None, ValueKind::Arg, "Compression algorithm"),
            flag("--undo", None, "Decompress"),
            flag("--dry-run", None, "Print the command only"),
            HELP,
        ],
    },
    CommandSpec {
        name: "mcp",
        summary: "Run as an MCP server on stdio",
        options: &[HELP],
    },
    CommandSpec {
        name: "config",
        summary: "Show or create configuration",
        options: &[flag("--init", None, "Write an example config file"), HELP],
    },
    CommandSpec {
        name: "completions",
        summary: "Print a shell completion script",
        options: &[HELP],
    },
    CommandSpec {
        name: "help",
        summary: "Show help for a command",
        options: &[],
    },
    CommandSpec {
        name: "version",
        summary: "Print the version",
        options: &[],
    },
];

fn option_words(command: &CommandSpec) -> Vec<String> {
    let mut out = Vec::new();
    for opt in command.options {
        if let Some(short) = opt.short {
            out.push(short.to_string());
        }
        out.push(opt.long.to_string());
    }
    out
}

fn bash_script() -> String {
    let mut s = String::from(
        r#"_agentdisk() {
    local cur prev cmd i
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"
    cmd=""
    for ((i = 1; i < COMP_CWORD; i++)); do
        case "${COMP_WORDS[i]}" in
            -*) ;;
            *) cmd="${COMP_WORDS[i]}"; break ;;
        esac
    done
    if [[ -z "$cmd" ]]; then
        COMPREPLY=($(compgen -W "%COMMANDS% -h --help -V --version" -- "$cur"))
        return
    fi
    case "$cmd" in
"#,
    );
    let command_words = COMMANDS
        .iter()
        .map(|c| c.name)
        .collect::<Vec<_>>()
        .join(" ");
    s = s.replace("%COMMANDS%", &command_words);
    for command in COMMANDS {
        s.push_str(&format!("        {})\n", command.name));
        if command.name == "completions" {
            s.push_str(
                "            COMPREPLY=($(compgen -W \"bash zsh fish powershell\" -- \"$cur\"))\n            ;;\n",
            );
            continue;
        }
        let mut value_cases = Vec::new();
        for opt in command.options {
            if matches!(opt.value, ValueKind::Dir | ValueKind::File) {
                if let Some(short) = opt.short {
                    value_cases.push(format!("{short}|{}", opt.long));
                } else {
                    value_cases.push(opt.long.to_string());
                }
            }
        }
        if !value_cases.is_empty() {
            s.push_str("            case \"$prev\" in\n");
            for case in value_cases {
                let action = if case.contains("compare") {
                    "compgen -f -- \"$cur\""
                } else {
                    "compgen -d -- \"$cur\""
                };
                s.push_str(&format!(
                    "                {case}) COMPREPLY=($({action})); return ;;\n"
                ));
            }
            s.push_str("            esac\n");
        }
        let words = option_words(command).join(" ");
        s.push_str(&format!(
            "            COMPREPLY=($(compgen -W \"{words}\" -- \"$cur\"))\n            ;;\n"
        ));
    }
    s.push_str(
        r#"        *)
            COMPREPLY=()
            ;;
    esac
}
complete -F _agentdisk agentdisk
"#,
    );
    s
}

fn zsh_script() -> String {
    let mut s = String::from(
        r#"#compdef agentdisk

_agentdisk() {
    local -a commands
    commands=(
"#,
    );
    for command in COMMANDS {
        s.push_str(&format!(
            "        '{}:{}\\n'",
            command.name, command.summary
        ));
    }
    s.push_str(
        r#"    )
    _arguments -C \
        '1:command:->cmds' \
        '*::arg:->args'
    case $state in
        cmds)
            _describe 'command' commands
            ;;
        args)
            case $words[1] in
"#,
    );
    for command in COMMANDS {
        s.push_str(&format!("                {})\n", command.name));
        if command.name == "completions" {
            s.push_str("                    _arguments '1:shell:(bash zsh fish powershell)' '--help[Print help]' '-h[Print help]'\n");
            s.push_str("                    ;;\n");
            continue;
        }
        if command.options.is_empty() {
            s.push_str("                    ;;\n");
            continue;
        }
        s.push_str("                    _arguments \\\n");
        let last = command.options.len() - 1;
        for (idx, opt) in command.options.iter().enumerate() {
            let mut spec = if let Some(short) = opt.short {
                format!("'{}[{}]' '{}[{}]'", short, opt.help, opt.long, opt.help)
            } else {
                format!("'{}[{}]'", opt.long, opt.help)
            };
            if opt.value != ValueKind::None {
                let action = match opt.value {
                    ValueKind::Dir => "_files -/",
                    ValueKind::File => "_files",
                    ValueKind::None | ValueKind::Arg => "",
                };
                if let Some(short) = opt.short {
                    spec = format!(
                        "'{}[{}]:value:{action}' '{}[{}]:value:{action}'",
                        short, opt.help, opt.long, opt.help
                    );
                } else {
                    spec = format!("'{}[{}]:value:{action}'", opt.long, opt.help);
                }
            }
            let suffix = if idx == last { "\n" } else { " \\\n" };
            s.push_str(&format!("                        {spec}{suffix}"));
        }
        s.push_str("                    ;;\n");
    }
    s.push_str(
        r#"            esac
            ;;
    esac
}

compdef _agentdisk agentdisk
"#,
    );
    s
}

fn fish_script() -> String {
    let mut s = String::from("complete -c agentdisk -f\n");
    for command in COMMANDS {
        let condition = if command.name == "help" || command.name == "version" {
            String::new()
        } else {
            " -n __fish_use_subcommand".to_string()
        };
        s.push_str(&format!(
            "complete -c agentdisk{condition} -a '{}' -d '{}'\n",
            command.name, command.summary
        ));
        if command.name == "completions" {
            s.push_str(
                "complete -c agentdisk -n '__fish_seen_subcommand_from completions' -a 'bash zsh fish powershell'\n",
            );
        }
        for opt in command.options {
            let cond = if command.name == "help" || command.name == "version" {
                String::new()
            } else {
                format!(" -n '__fish_seen_subcommand_from {}'", command.name)
            };
            let short = opt
                .short
                .map(|s| format!(" -s {}", s.trim_start_matches('-')))
                .unwrap_or_default();
            let arg = match opt.value {
                ValueKind::None => String::new(),
                ValueKind::Arg => " -r".to_string(),
                ValueKind::Dir => " -r -a '(__fish_complete_directories)'".to_string(),
                ValueKind::File => " -r -a '(__fish_complete_path)'".to_string(),
            };
            s.push_str(&format!(
                "complete -c agentdisk{cond}{short} -l {} -d '{}'{arg}\n",
                opt.long.trim_start_matches("--"),
                opt.help
            ));
        }
    }
    s
}

fn powershell_script() -> String {
    let mut s = String::from(
        r#"Register-ArgumentCompleter -Native -CommandName agentdisk -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)
    $tokens = $commandAst.CommandElements
    $command = $null
    for ($i = 1; $i -lt $tokens.Count; $i++) {
        $text = $tokens[$i].Extent.Text
        if (-not $text.StartsWith('-')) {
            $command = $text
            break
        }
    }
    if (-not $command) {
        $candidates = @('help', 'version', '-h', '--help', '-V', '--version', 'completions')
    } else {
        switch ($command) {
"#,
    );
    for command in COMMANDS {
        let mut words: Vec<String> = command
            .options
            .iter()
            .flat_map(|opt| {
                let mut v = Vec::new();
                if let Some(short) = opt.short {
                    v.push(format!("'{short}'"));
                }
                v.push(format!("'{}'", opt.long));
                v
            })
            .collect();
        if command.name == "completions" {
            words.push("'bash'".into());
            words.push("'zsh'".into());
            words.push("'fish'".into());
            words.push("'powershell'".into());
        }
        s.push_str(&format!(
            "            '{}' {{ $candidates = @({}) }}\n",
            command.name,
            words.join(", ")
        ));
    }
    s.push_str(
        r#"            default { $candidates = @() }
        }
    }
    $candidates | Where-Object { $_ -like "$wordToComplete*" } | ForEach-Object {
        [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)
    }
}
"#,
    );
    s
}

/// Return the completion script for `shell`, or `None` for an unknown shell.
pub fn script(shell: &str) -> Option<String> {
    match shell {
        "bash" => Some(bash_script()),
        "zsh" => Some(zsh_script()),
        "fish" => Some(fish_script()),
        "powershell" => Some(powershell_script()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every arm of `run_command` in main.rs must have a completion entry.
    #[test]
    fn every_dispatched_command_has_completions() {
        // Normalize checkout line endings (CRLF on Windows) before parsing.
        let source = include_str!("main.rs").replace("\r\n", "\n");
        let start = source.find("fn run_command(").expect("run_command exists");
        let body = &source[start..];
        let match_at = body.find("match cmd {").expect("match cmd exists");
        let end = body[match_at..]
            .find("\n    }\n}")
            .expect("end of run_command");
        let mut seen = 0;
        for line in body[match_at..match_at + end].lines() {
            let line = line.trim();
            let Some(rest) = line.strip_prefix('"') else {
                continue;
            };
            let Some((name, _)) = rest.split_once('"') else {
                continue;
            };
            if !line[name.len() + 2..].trim_start().starts_with("=>") {
                continue;
            }
            seen += 1;
            assert!(
                COMMANDS.iter().any(|c| c.name == name),
                "command '{name}' is dispatched but missing from the completions table"
            );
        }
        assert!(
            seen >= 15,
            "expected to find run_command arms, found {seen}"
        );
    }

    #[test]
    fn scripts_contain_every_command_and_option() {
        for shell in ["bash", "zsh", "fish", "powershell"] {
            let script = script(shell).unwrap();
            for command in COMMANDS {
                assert!(
                    script.contains(command.name),
                    "{shell}: missing command {}",
                    command.name
                );
                for opt in command.options {
                    let long = opt.long.trim_start_matches('-');
                    let long_ok = if shell == "fish" {
                        script.contains(&format!("-l {long}"))
                    } else {
                        script.contains(opt.long)
                    };
                    assert!(
                        long_ok,
                        "{shell}: missing option {} for {}",
                        opt.long, command.name
                    );
                    if let Some(short) = opt.short {
                        let short_ok = if shell == "fish" {
                            script.contains(&format!("-s {}", short.trim_start_matches('-')))
                        } else {
                            script.contains(short)
                        };
                        assert!(
                            short_ok,
                            "{shell}: missing option {short} for {}",
                            command.name
                        );
                    }
                }
            }
        }
    }
}
