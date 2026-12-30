//! `agentdisk check`: a fast health check for hooks (no deep scan).

use crate::adapters::Kind;
use crate::cleanup;
use crate::json::Value;
use crate::paths::{self, display};
use crate::scan;
use crate::size::{self, human};
use crate::sys;
use crate::util;
use std::path::{Path, PathBuf};

/// Free space at one folder.
#[derive(Debug)]
pub struct Drive {
    pub path: PathBuf,
    pub free: u64,
    pub total: u64,
}

#[derive(Debug)]
pub struct Health {
    /// The home drive.
    pub free: Option<u64>,
    pub total: Option<u64>,
    /// The other drives that were asked about.
    pub other_drives: Vec<Drive>,
    pub worktrees: Vec<(String, usize)>,
    /// Bytes in quarantine that are old enough for `purge`.
    pub quarantine_ready: u64,
    pub warnings: Vec<String>,
}

/// Drives of `paths` other than the home drive, each once.
fn other_drives(paths: &[PathBuf]) -> Vec<Drive> {
    let mut seen = vec![sys::volume_of(&paths::home())];
    let mut out = Vec::new();
    for p in paths {
        let path = std::path::absolute(p).unwrap_or_else(|_| p.clone());
        let volume = sys::volume_of(&path);
        if volume.is_none() || seen.contains(&volume) {
            continue;
        }
        seen.push(volume);
        if let Some((free, total)) = sys::disk_space(&path) {
            out.push(Drive { path, free, total });
        }
    }
    out
}

/// `paths` are folders whose drives matter too, such as the current project.
pub fn run(
    min_free_gb: u64,
    max_worktrees: usize,
    adapter_dirs: &[PathBuf],
    paths: &[PathBuf],
) -> Health {
    run_with_min_free_bytes(
        min_free_gb.saturating_mul(crate::fit::GIB),
        max_worktrees,
        adapter_dirs,
        paths,
    )
}

/// Same as [`run`], taking the minimum free space threshold directly in bytes
/// (so fractional GiB thresholds such as `0.5` work without truncation).
pub fn run_with_min_free_bytes(
    min_free_bytes: u64,
    max_worktrees: usize,
    adapter_dirs: &[PathBuf],
    paths: &[PathBuf],
) -> Health {
    let (adapters, _) = scan::load_adapters(adapter_dirs);
    let disk = sys::disk_space(&paths::home());
    let mut per_agent = Vec::new();
    for a in &adapters {
        let n: usize = a
            .paths
            .iter()
            .filter(|p| p.kind == Kind::Worktree && p.applies_here())
            .map(|p| p.worktree_dirs().len())
            .sum();
        if n > 0 {
            per_agent.push((a.name.clone(), n));
        }
    }
    let mut warnings = Vec::new();
    if let Some((free, _)) = disk {
        if let Some(warning) = low_space_warning_bytes(free, min_free_bytes, None) {
            warnings.push(warning);
        }
    }
    let other_drives = other_drives(paths);
    for d in &other_drives {
        warnings.extend(low_space_warning_bytes(
            d.free,
            min_free_bytes,
            Some(&d.path),
        ));
    }
    let total: usize = per_agent.iter().map(|x| x.1).sum();
    if total > max_worktrees {
        let cmd = util::cmd();
        warnings.push(format!(
            "{total} agent worktrees on disk. Run `{cmd} plan` to see which are safe to clean."
        ));
    }
    let quarantine_ready = cleanup::ready_quarantine_bytes(size::now_secs(), 7);
    if quarantine_ready > 0 {
        let cmd = util::cmd();
        warnings.push(format!(
            "Quarantine holds {} that is ready to delete: {cmd} purge",
            human(quarantine_ready)
        ));
    }
    Health {
        free: disk.map(|d| d.0),
        total: disk.map(|d| d.1),
        other_drives,
        worktrees: per_agent,
        quarantine_ready,
        warnings,
    }
}

fn low_space_warning_bytes(free: u64, min_free_bytes: u64, at: Option<&Path>) -> Option<String> {
    let place = at
        .map(|p| format!(" at {}", display(p)))
        .unwrap_or_default();
    let cmd = util::cmd();
    (free < min_free_bytes).then(|| {
        format!(
            "Low disk space: {} free{place}. Run `{cmd} scan` to see what agents left behind.",
            human(free)
        )
    })
}

#[cfg(test)]
fn low_space_warning(free: u64, min_free_gb: u64, at: Option<&Path>) -> Option<String> {
    low_space_warning_bytes(free, min_free_gb.saturating_mul(crate::fit::GIB), at)
}

pub fn render(h: &Health) -> String {
    let mut out = String::new();
    if h.warnings.is_empty() {
        out.push_str("agentdisk: OK");
        if let Some(f) = h.free {
            out.push_str(&format!(" ({} free)", human(f)));
        }
        out.push('\n');
    } else {
        for w in &h.warnings {
            out.push_str(&format!("agentdisk: {w}\n"));
        }
    }
    out
}

pub fn to_json(h: &Health) -> Value {
    Value::obj(vec![
        ("schema_version", 1u64.into()),
        ("free_bytes", h.free.into()),
        ("total_bytes", h.total.into()),
        ("quarantine_ready_bytes", h.quarantine_ready.into()),
        (
            "other_drives",
            h.other_drives
                .iter()
                .map(|d| {
                    Value::obj(vec![
                        ("path", display(&d.path).into()),
                        ("free_bytes", d.free.into()),
                        ("total_bytes", d.total.into()),
                    ])
                })
                .collect::<Vec<_>>()
                .into(),
        ),
        (
            "agent_worktrees",
            Value::Obj(
                h.worktrees
                    .iter()
                    .map(|(n, c)| (n.clone(), Value::from(*c)))
                    .collect(),
            ),
        ),
        (
            "warnings",
            h.warnings
                .iter()
                .map(|w| Value::from(w.as_str()))
                .collect::<Vec<_>>()
                .into(),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn huge_free_space_thresholds_still_warn() {
        for min_free_gb in [1 << 34, u64::MAX] {
            assert_eq!(
                low_space_warning(10 * 1024 * 1024 * 1024, min_free_gb, None),
                Some("Low disk space: 10.00 GiB free. Run `agentdisk scan` to see what agents left behind.".into())
            );
        }
    }

    #[test]
    fn ordinary_free_space_thresholds_keep_their_boundary() {
        let gib = 1024 * 1024 * 1024;
        assert!(low_space_warning(19 * gib, 20, None).is_some());
        assert_eq!(low_space_warning(20 * gib, 20, None), None);
        assert_eq!(low_space_warning(21 * gib, 20, None), None);
        assert_eq!(low_space_warning(0, 0, None), None);
    }
}
