//! Read-only detection of Jujutsu (`jj`) workspaces.
//!
//! Each workspace has a `.jj` directory at its root. Its `.jj/repo` entry is a
//! directory in the main workspace, or a file in a linked workspace holding
//! the path of the shared repository (relative to `.jj/`). Reading that
//! metadata needs no `jj` process and writes nothing.

use crate::paths::canon;
use std::fs;
use std::path::{Path, PathBuf};

/// Why a Jujutsu workspace is always skipped by cleanup.
pub const NEVER_PLANNED: &str = "Jujutsu (jj) workspace; never planned for cleanup";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    /// Root folder of this workspace.
    pub path: PathBuf,
    /// Root folder of the shared repository (the main workspace).
    pub repo: PathBuf,
}

/// True when `path` itself has a `.jj` directory.
pub fn is_workspace_root(path: &Path) -> bool {
    path.join(".jj").is_dir()
}

/// Nearest ancestor (or self) of `path` that is a Jujutsu workspace root.
pub fn workspace_root(path: &Path) -> Option<PathBuf> {
    path.ancestors().find(|a| is_workspace_root(a)).map(canon)
}

fn shared_repo_root(workspace: &Path) -> Option<PathBuf> {
    let jj_dir = workspace.join(".jj");
    let repo_entry = jj_dir.join("repo");
    let meta = fs::metadata(&repo_entry).ok()?;
    let repo_dir = if meta.is_dir() {
        canon(&repo_entry)
    } else if meta.is_file() {
        let target = fs::read_to_string(&repo_entry).ok()?;
        let target = target.trim();
        if target.is_empty() {
            return None;
        }
        let target = Path::new(target);
        let joined = if target.is_absolute() {
            target.to_path_buf()
        } else {
            jj_dir.join(target)
        };
        let resolved = canon(&joined);
        if !resolved.is_dir() {
            return None;
        }
        resolved
    } else {
        return None;
    };
    if !repo_dir.is_dir() {
        return None;
    }
    let jj_dir = repo_dir.parent()?;
    if jj_dir.file_name()? != ".jj" {
        return None;
    }
    Some(canon(jj_dir.parent()?))
}

/// Resolve `root` when it is a Jujutsu workspace root.
pub fn workspace_at(root: &Path) -> Option<Workspace> {
    if !is_workspace_root(root) {
        return None;
    }
    let path = canon(root);
    let repo = shared_repo_root(&path)?;
    Some(Workspace { path, repo })
}

/// Find the Jujutsu workspace containing `path`, if any.
pub fn workspace(path: &Path) -> Option<Workspace> {
    let root = workspace_root(path)?;
    workspace_at(&root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::temp_dir;

    fn main_repo(root: &Path) -> PathBuf {
        let repo = root.join("repo");
        fs::create_dir_all(repo.join(".jj/repo/workspace_store")).unwrap();
        fs::create_dir_all(repo.join("src")).unwrap();
        repo
    }

    #[test]
    fn main_workspace_resolves_its_own_repo() {
        let root = temp_dir("jj-main");
        let repo = main_repo(&root);
        let ws = workspace(&repo).expect("main workspace");
        assert_eq!(ws.path, canon(&repo));
        assert_eq!(ws.repo, canon(&repo));
        assert_eq!(workspace_root(&repo.join("src/deep")), Some(canon(&repo)));
        assert!(!is_workspace_root(&root));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn linked_workspace_repo_file_is_relative_to_dot_jj() {
        let root = temp_dir("jj-linked");
        let repo = main_repo(&root);
        let linked = root.join("linked");
        fs::create_dir_all(linked.join(".jj")).unwrap();
        fs::write(linked.join(".jj/repo"), "../../repo/.jj/repo\n").unwrap();
        fs::create_dir_all(linked.join("src")).unwrap();

        let ws = workspace(&linked.join("src")).expect("linked workspace");
        assert_eq!(ws.path, canon(&linked));
        assert_eq!(ws.repo, canon(&repo));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn linked_workspace_accepts_absolute_repo_path_with_newline() {
        let root = temp_dir("jj-absolute");
        let repo = main_repo(&root);
        let linked = root.join("nested/linked");
        fs::create_dir_all(linked.join(".jj")).unwrap();
        fs::write(
            linked.join(".jj/repo"),
            format!("{}\r\n", repo.join(".jj/repo").display()),
        )
        .unwrap();

        let ws = workspace_at(&linked).expect("linked workspace");
        assert_eq!(ws.path, canon(&linked));
        assert_eq!(ws.repo, canon(&repo));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn broken_or_foreign_repo_targets_are_not_workspaces() {
        let root = temp_dir("jj-broken");
        let linked = root.join("linked");
        fs::create_dir_all(linked.join(".jj")).unwrap();
        fs::write(linked.join(".jj/repo"), "../../missing/.jj/repo\n").unwrap();
        assert!(workspace(&linked).is_none());
        assert_eq!(workspace_root(&linked), Some(canon(&linked)));

        let file_target = root.join("plain-file");
        fs::write(&file_target, "not a repo").unwrap();
        fs::write(linked.join(".jj/repo"), "../../plain-file\n").unwrap();
        assert!(workspace(&linked).is_none());

        let not_jj = root.join("not-jj");
        fs::create_dir_all(not_jj.join("repo")).unwrap();
        fs::write(linked.join(".jj/repo"), "../../not-jj/repo\n").unwrap();
        assert!(workspace(&linked).is_none());

        fs::write(linked.join(".jj/repo"), "  \n").unwrap();
        assert!(workspace(&linked).is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
