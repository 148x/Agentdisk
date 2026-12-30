//! `agentdisk fit`: will this work still fit on the disk? Read-only.
//!
//! Agents make worktrees and start builds without looking at free space, and a
//! disk that fills up halfway breaks builds and caches. This estimates what new
//! worktrees of a repository cost, from the checkout and the dependency and
//! build folders it has now, and compares that with the free space.

use crate::git;
use crate::json::Value;
use crate::paths::{self, canon, display};
use crate::projects;
use crate::size::{self, human};
use crate::sys;
use crate::util;
use std::path::{Path, PathBuf};

pub const GIB: u64 = 1024 * 1024 * 1024;

/// Convert a non-negative finite GiB value into bytes, saturating at `u64::MAX`
/// on very large inputs instead of overflowing.
pub fn gb_to_bytes(gb: f64) -> Result<u64, &'static str> {
    if !gb.is_finite() || gb < 0.0 {
        return Err("expected a non-negative finite number");
    }
    let bytes = (gb * GIB as f64).round();
    if !bytes.is_finite() || bytes >= u64::MAX as f64 {
        return Ok(u64::MAX);
    }
    Ok(bytes as u64)
}

/// Parse a decimal GiB string (e.g. `"0.5"`, `"1.5"`, `"20"`) into bytes.
/// Refuses negative values, `nan`, `inf`, and non-numeric text, and saturates
/// very large numbers to `u64::MAX`.
pub fn parse_gb_bytes(s: &str) -> Result<u64, &'static str> {
    if s.starts_with('-') {
        return Err("expected a non-negative finite number");
    }
    let gb: f64 = s
        .parse()
        .map_err(|_| "expected a non-negative finite number")?;
    gb_to_bytes(gb)
}

#[derive(Debug, Clone)]
pub struct FitOptions {
    /// A folder inside the repository.
    pub repo: PathBuf,
    /// How many new worktrees.
    pub copies: u64,
    /// Other space the work needs.
    pub extra_bytes: u64,
    /// Where it will be written; the repository's own drive when `None`.
    pub at: Option<PathBuf>,
    /// Space that must stay free.
    pub keep_free_bytes: u64,
    pub max_depth: usize,
    pub threads: usize,
}

#[derive(Debug, Clone)]
pub struct BuildCost {
    pub path: PathBuf,
    pub ecosystem: &'static str,
    pub bytes: u64,
}

#[derive(Debug, Clone)]
pub struct Fit {
    pub repo: Option<PathBuf>,
    pub at: PathBuf,
    pub copies: u64,
    pub checkout_bytes: u64,
    /// Biggest first.
    pub build: Vec<BuildCost>,
    pub extra_bytes: u64,
    pub keep_free_bytes: u64,
    pub free_bytes: u64,
    pub total_bytes: u64,
}

impl Fit {
    /// One worktree after it has installed and built what this checkout has.
    pub fn per_worktree(&self) -> u64 {
        self.build
            .iter()
            .fold(self.checkout_bytes, |sum, b| sum.saturating_add(b.bytes))
    }
    pub fn needed(&self) -> u64 {
        self.per_worktree()
            .saturating_mul(self.copies)
            .saturating_add(self.extra_bytes)
    }
    pub fn fits(&self) -> bool {
        self.short() == 0
    }
    /// Bytes to free first.
    pub fn short(&self) -> u64 {
        self.needed()
            .saturating_add(self.keep_free_bytes)
            .saturating_sub(self.free_bytes)
    }
    /// How many worktrees fit next to the extra space. `None` without a repository.
    pub fn max_worktrees(&self) -> Option<u64> {
        let one = self.per_worktree();
        self.repo.as_ref()?;
        self.free_bytes
            .saturating_sub(self.keep_free_bytes)
            .saturating_sub(self.extra_bytes)
            .checked_div(one)
    }
}

/// What the tracked files take in a working tree. Files on disk are used and
/// not git's own sizes, because those are wrong for Git LFS.
fn checkout_bytes(root: &Path) -> Option<u64> {
    let list = git::git(root, &["ls-files", "-z"])?;
    let cluster = sys::cluster_size(root);
    Some(
        list.split('\0')
            .filter(|name| !name.is_empty())
            .filter_map(|name| {
                let path = root.join(name);
                let meta = std::fs::symlink_metadata(&path).ok()?;
                meta.is_file()
                    .then(|| sys::allocated(&path, &meta, cluster))
            })
            .sum(),
    )
}

/// Dependency and build folders of this checkout, not those of other
/// repositories or worktrees inside it. Only bytes a copy would really add:
/// files shared by hardlink (pnpm, uv) cost nothing.
fn build_costs(
    root: &Path,
    max_depth: usize,
    threads: usize,
    progress: Option<&(dyn Fn(u64, u64) + Sync)>,
) -> Vec<BuildCost> {
    let found = projects::walk(&[root.to_path_buf()], max_depth);
    let mut out: Vec<BuildCost> = found
        .eco
        .into_iter()
        .filter(|e| e.path.ancestors().find(|a| a.join(".git").exists()) == Some(root))
        .map(|e| BuildCost {
            bytes: size::measure_with_progress(&e.path, threads, progress)
                .map(|t| t.reclaimable_bytes)
                .unwrap_or(0),
            ecosystem: e.rule.ecosystem,
            path: e.path,
        })
        .filter(|b| b.bytes > 0)
        .collect();
    out.sort_by_key(|b| std::cmp::Reverse(b.bytes));
    out
}

/// The main checkout of the repository around `dir`: it usually has everything
/// installed and built, a fresh worktree does not.
fn main_checkout(dir: &Path) -> Option<PathBuf> {
    git::worktrees(dir)
        .into_iter()
        // For a submodule git lists its folder under .git/modules here.
        .find(|w| w.is_main && !w.bare && w.path.join(".git").exists())
        .map(|w| w.path)
        .or_else(|| {
            git::git(dir, &["rev-parse", "--show-toplevel"]).map(|s| PathBuf::from(s.trim()))
        })
        .map(|p| canon(&p))
}

pub fn run(opts: &FitOptions) -> Result<Fit, String> {
    run_with_progress(opts, None)
}

/// Like `run`, and lets the caller see measurement progress.
pub fn run_with_progress(
    opts: &FitOptions,
    progress: Option<&(dyn Fn(u64, u64) + Sync)>,
) -> Result<Fit, String> {
    let dir = std::path::absolute(&opts.repo).map_err(|e| e.to_string())?;
    if !dir.is_dir() {
        return Err(format!("not a folder: {}", display(&dir)));
    }
    let repo = if opts.copies == 0 {
        None
    } else {
        Some(main_checkout(&dir).ok_or_else(|| {
            format!(
                "{} is not in a git repository; to check only an amount of space, use 0 worktrees and say how much you need",
                display(&dir)
            )
        })?)
    };
    let at = match &opts.at {
        Some(p) => std::path::absolute(p).map_err(|e| e.to_string())?,
        None => repo.clone().unwrap_or(dir),
    };
    let (free_bytes, total_bytes) = sys::disk_space(&at)
        .ok_or_else(|| format!("could not read the free space at {}", display(&at)))?;
    let (checkout, build) = match &repo {
        Some(root) => (
            checkout_bytes(root)
                .ok_or_else(|| format!("could not list the files of {}", display(root)))?,
            build_costs(root, opts.max_depth, opts.threads, progress),
        ),
        None => (0, Vec::new()),
    };
    Ok(Fit {
        repo,
        at,
        copies: opts.copies,
        checkout_bytes: checkout,
        build,
        extra_bytes: opts.extra_bytes,
        keep_free_bytes: opts.keep_free_bytes,
        free_bytes,
        total_bytes,
    })
}

/// Whole GiB to ask `plan --free` for, rounded up.
fn short_gib(f: &Fit) -> u64 {
    f.short().div_ceil(GIB)
}

pub fn render(f: &Fit) -> String {
    let mut out = format!(
        "agentdisk fit: {}\n\n",
        if f.fits() {
            "YES, it fits"
        } else {
            "NO, it does not fit"
        }
    );
    if let Some(repo) = &f.repo {
        out.push_str(&format!("  Repository:    {}\n", display(repo)));
        out.push_str(&format!(
            "  One worktree:  {} ({} files, {} dependencies and build output)\n",
            human(f.per_worktree()),
            human(f.checkout_bytes),
            human(f.per_worktree() - f.checkout_bytes)
        ));
        for b in f.build.iter().take(5) {
            let name = b.path.strip_prefix(repo).unwrap_or(&b.path);
            out.push_str(&format!(
                "                 {:>10}  {} ({})\n",
                human(b.bytes),
                paths::slashed(name),
                b.ecosystem
            ));
        }
        if f.build.len() > 5 {
            out.push_str(&format!(
                "                 … and {} more folders\n",
                f.build.len() - 5
            ));
        }
    }
    let mut parts = Vec::new();
    if f.copies > 0 {
        parts.push(format!("{} worktree(s)", f.copies));
    }
    if f.extra_bytes > 0 {
        parts.push(format!("{} extra", human(f.extra_bytes)));
    }
    out.push_str(&format!(
        "  Needed:        {} for {}\n",
        human(f.needed()),
        parts.join(" + ")
    ));
    out.push_str(&format!(
        "  Free:          {} of {} at {}, of which {} must stay free\n",
        human(f.free_bytes),
        human(f.total_bytes),
        display(&f.at),
        human(f.keep_free_bytes)
    ));
    if let Some(n) = f.max_worktrees() {
        out.push_str(&format!("  Room for:      {n} worktree(s)\n"));
    }
    if !f.fits() {
        out.push_str(&format!(
            "\nFree {} first: {} plan -p <projects folder> --free {}\n",
            human(f.short()),
            util::cmd(),
            short_gib(f)
        ));
    }
    if f.repo.is_some() {
        out.push_str(
            "\nAn estimate: a new worktree is taken to install and build what the main checkout has now.\n",
        );
    }
    out
}

pub fn to_json(f: &Fit) -> Value {
    Value::obj(vec![
        ("schema_version", 1u64.into()),
        ("fits", f.fits().into()),
        ("repo", f.repo.as_ref().map(|p| display(p)).into()),
        ("at", display(&f.at).into()),
        ("worktrees", f.copies.into()),
        ("checkout_bytes", f.checkout_bytes.into()),
        ("per_worktree_bytes", f.per_worktree().into()),
        ("extra_bytes", f.extra_bytes.into()),
        ("needed_bytes", f.needed().into()),
        ("free_bytes", f.free_bytes.into()),
        ("total_bytes", f.total_bytes.into()),
        ("keep_free_bytes", f.keep_free_bytes.into()),
        ("short_bytes", f.short().into()),
        ("max_worktrees", f.max_worktrees().into()),
        (
            "build_folders",
            f.build
                .iter()
                .map(|b| {
                    Value::obj(vec![
                        ("path", display(&b.path).into()),
                        ("ecosystem", b.ecosystem.into()),
                        ("bytes", b.bytes.into()),
                    ])
                })
                .collect::<Vec<_>>()
                .into(),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit(copies: u64, free: u64) -> Fit {
        Fit {
            repo: (copies > 0).then(|| PathBuf::from("repo")),
            at: PathBuf::from("repo"),
            copies,
            checkout_bytes: GIB,
            build: vec![BuildCost {
                path: PathBuf::from("repo/target"),
                ecosystem: "rust",
                bytes: 3 * GIB,
            }],
            extra_bytes: 2 * GIB,
            keep_free_bytes: 10 * GIB,
            free_bytes: free,
            total_bytes: 100 * GIB,
        }
    }

    #[test]
    fn needs_checkout_build_extra_and_the_reserve() {
        let exact = fit(2, 20 * GIB); // 2 * (1 + 3) + 2 + 10
        assert_eq!(exact.needed(), 10 * GIB);
        assert!(exact.fits());
        assert_eq!(exact.max_worktrees(), Some(2));
        let short = fit(2, 20 * GIB - 1);
        assert!(!short.fits());
        assert_eq!(short.short(), 1);
        assert_eq!(short.max_worktrees(), Some(1));
        assert!(render(&short).contains("--free 1\n"));
    }

    #[test]
    fn huge_numbers_do_not_wrap_into_a_yes() {
        let f = fit(u64::MAX, 50 * GIB);
        assert_eq!(f.needed(), u64::MAX);
        assert!(!f.fits());
    }

    #[test]
    fn full_disk_has_room_for_none() {
        assert_eq!(fit(1, 0).max_worktrees(), Some(0));
    }

    #[test]
    fn parse_gb_bytes_handles_decimals_errors_and_overflow() {
        assert_eq!(parse_gb_bytes("0"), Ok(0));
        assert_eq!(parse_gb_bytes("0.5"), Ok(GIB / 2));
        assert_eq!(parse_gb_bytes("1.5"), Ok(GIB + GIB / 2));
        assert_eq!(parse_gb_bytes("2"), Ok(2 * GIB));
        assert_eq!(parse_gb_bytes("1e30"), Ok(u64::MAX));
        assert_eq!(gb_to_bytes(f64::MAX), Ok(u64::MAX));

        for bad in [
            "-0.5", "-1", "-0", "nan", "NaN", "inf", "-inf", "infinity", "abc", "",
        ] {
            assert!(
                parse_gb_bytes(bad).is_err(),
                "expected '{bad}' to be rejected"
            );
        }
        assert!(gb_to_bytes(-0.5).is_err());
        assert!(gb_to_bytes(f64::NAN).is_err());
        assert!(gb_to_bytes(f64::INFINITY).is_err());
        assert!(gb_to_bytes(f64::NEG_INFINITY).is_err());
    }
}
