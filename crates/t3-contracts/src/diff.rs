//! A thread's cumulative diff, from `orchestration.getFullThreadDiff`.

use serde::{Deserialize, Serialize};

pub const GET_FULL_THREAD_DIFF: &str = "orchestration.getFullThreadDiff";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThreadDiff {
    pub thread_id: String,
    pub from_turn_count: u64,
    pub to_turn_count: u64,
    pub diff: String,
    pub repositories: Vec<RepositoryDiff>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RepositoryDiff {
    pub name: String,
    pub repository_path: String,
    pub relative_path: String,
    pub diff: String,
}

impl ThreadDiff {
    /// Every patch to show, naming the repository when the thread touches several.
    pub fn patches(&self) -> Vec<(String, &str)> {
        let mut patches = Vec::new();
        if !self.diff.trim().is_empty() {
            patches.push(("".to_owned(), self.diff.as_str()));
        }
        for repository in &self.repositories {
            if !repository.diff.trim().is_empty() {
                patches.push((repository.name.clone(), repository.diff.as_str()));
            }
        }
        patches
    }

    pub fn is_empty(&self) -> bool {
        self.patches().is_empty()
    }
}

/// One parsed file section of a unified diff.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiffFile {
    pub path: String,
    pub lines: Vec<DiffLine>,
    pub additions: usize,
    pub deletions: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLineKind {
    Header,
    Hunk,
    Addition,
    Deletion,
    Context,
    Meta,
}

/// Splits a unified diff into files and colors their lines.
pub fn parse_diff(diff: &str) -> Vec<DiffFile> {
    let mut files: Vec<DiffFile> = Vec::new();
    let mut current: Option<DiffFile> = None;
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            if let Some(file) = current.take() {
                files.push(file);
            }
            let path = line
                .split(" b/")
                .nth(1)
                .map(str::to_owned)
                .unwrap_or_else(|| line.to_owned());
            current = Some(DiffFile {
                path,
                ..DiffFile::default()
            });
            continue;
        }
        let file = current.get_or_insert_with(DiffFile::default);
        if file.path.is_empty() {
            if let Some(path) = line.strip_prefix("+++ b/") {
                file.path = path.to_owned();
            } else if let Some(path) = line.strip_prefix("+++ ") {
                file.path = path.to_owned();
            }
        }
        let kind = if line.starts_with("@@") {
            DiffLineKind::Hunk
        } else if line.starts_with("+++") || line.starts_with("---") || line.starts_with("index ") {
            DiffLineKind::Header
        } else if line.starts_with('+') {
            file.additions += 1;
            DiffLineKind::Addition
        } else if line.starts_with('-') {
            file.deletions += 1;
            DiffLineKind::Deletion
        } else if line.starts_with('\\') {
            DiffLineKind::Meta
        } else {
            DiffLineKind::Context
        };
        file.lines.push(DiffLine {
            kind,
            text: line.to_owned(),
        });
    }
    if let Some(file) = current {
        files.push(file);
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unified_diff_splits_into_files_with_counts() {
        let diff = "\
diff --git a/src/a.rs b/src/a.rs
index 111..222 100644
--- a/src/a.rs
+++ b/src/a.rs
@@ -1,2 +1,3 @@
 fn main() {
-    old();
+    new();
+    more();
 }
";
        let files = parse_diff(diff);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "src/a.rs");
        assert_eq!(files[0].additions, 2);
        assert_eq!(files[0].deletions, 1);
        assert!(
            files[0]
                .lines
                .iter()
                .any(|line| line.kind == DiffLineKind::Hunk)
        );
    }

    #[test]
    fn a_thread_diff_with_repositories_lists_each_patch() {
        let diff = ThreadDiff {
            diff: "root patch".to_owned(),
            repositories: vec![RepositoryDiff {
                name: "repo".to_owned(),
                diff: "repo patch".to_owned(),
                ..RepositoryDiff::default()
            }],
            ..ThreadDiff::default()
        };
        assert_eq!(diff.patches().len(), 2);
    }
}
