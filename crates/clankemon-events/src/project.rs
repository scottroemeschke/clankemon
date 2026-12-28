//! Which project a folder belongs to: the whole Git repo, or else the folder itself.

use std::path::{Path, PathBuf};

pub fn of(folder: &Path) -> PathBuf {
    for parent in folder.ancestors() {
        let git = parent.join(".git");
        if git.is_dir() {
            return parent.to_path_buf();
        }
        // In a worktree, `.git` is a file: "gitdir: /path/to/repo/.git/worktrees/name".
        if let Ok(text) = std::fs::read_to_string(&git) {
            let target = text.trim().strip_prefix("gitdir:").map(|t| parent.join(t.trim()));
            let main = target.as_deref().and_then(|t| {
                let is_worktree = t.parent()?.file_name()? == "worktrees";
                is_worktree.then(|| t.ancestors().nth(3)).flatten()
            });
            // A submodule also has such a file. It's a repo of its own.
            return main.unwrap_or(parent).to_path_buf();
        }
    }
    folder.to_path_buf()
}

/// The name that people see.
pub fn name(project: &str) -> &str {
    project.rsplit(['/', '\\']).find(|p| !p.is_empty()).unwrap_or(project)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subfolders_and_worktrees_belong_to_the_repo() {
        let root = std::env::temp_dir().join(format!("clankemon-project-{}", std::process::id()));
        let (repo, tree, plain) = (root.join("repo"), root.join("tree"), root.join("plain"));
        for folder in
            [repo.join(".git/worktrees/tree"), repo.join("src/deep"), tree.join("src"), plain.clone()]
        {
            std::fs::create_dir_all(folder).unwrap();
        }
        let link = format!("gitdir: {}\n", repo.join(".git/worktrees/tree").display());
        std::fs::write(tree.join(".git"), link).unwrap();
        assert_eq!(of(&repo.join("src/deep")), repo);
        assert_eq!(of(&tree.join("src")), repo);
        assert_eq!(of(&plain), plain);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn names_work_with_both_kinds_of_slashes() {
        assert_eq!(name(r"C:\Users\me\blog"), "blog");
        assert_eq!(name("/home/me/blog/"), "blog");
    }
}
