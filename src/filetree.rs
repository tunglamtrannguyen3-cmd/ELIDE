// src/filetree.rs
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct FileNode {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
    pub is_parent: bool,
}

pub struct FileTree {
    pub root: PathBuf,
    pub nodes: Vec<FileNode>,
    pub selected_idx: usize,
    pub expanded_dirs: HashSet<PathBuf>,
    pub is_visible: bool,
}

impl FileTree {
    pub fn new(root: PathBuf) -> Self {
        let root = std::fs::canonicalize(&root).unwrap_or(root);
        let mut t = Self {
            root,
            nodes: Vec::new(),
            selected_idx: 0,
            expanded_dirs: HashSet::new(),
            is_visible: false,
        };
        t.refresh();
        t
    }

    pub fn refresh(&mut self) {
        self.nodes.clear();
        let root = self.root.clone();
        self.visit(&root, 0);
        if self.nodes.is_empty() || self.selected_idx >= self.nodes.len() {
            self.selected_idx = 0;
        }
    }

    fn visit(&mut self, dir: &Path, depth: usize) {
        let mut entries: Vec<PathBuf> = match std::fs::read_dir(dir) {
            Ok(rd) => rd.flatten().map(|e| e.path()).collect(),
            Err(_) => return,
        };
        entries.retain(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|s| !s.starts_with('.') && s != "target" && s != "node_modules")
                .unwrap_or(false)
        });
        entries.sort_by(|a, b| {
            b.is_dir()
                .cmp(&a.is_dir())
                .then_with(|| a.file_name().cmp(&b.file_name()))
        });

        // ".." row at the root level, only when there's a parent to go to
        if depth == 0 {
            if let Some(parent) = dir.parent() {
                self.nodes.push(FileNode {
                    path: parent.to_path_buf(),
                    name: "..".to_string(),
                    depth: 0,
                    is_dir: true,
                    is_parent: true,
                });
            }
        }

        for path in entries {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("?")
                .to_string();
            let is_dir = path.is_dir();
            self.nodes.push(FileNode {
                path: path.clone(),
                name,
                depth,
                is_dir,
                is_parent: false,
            });
            if is_dir && self.expanded_dirs.contains(&path) {
                self.visit(&path, depth + 1);
            }
        }
    }

    pub fn move_selection(&mut self, delta: isize) {
        if self.nodes.is_empty() {
            return;
        }
        let new_idx = (self.selected_idx as isize + delta)
            .clamp(0, self.nodes.len() as isize - 1) as usize;
        self.selected_idx = new_idx;
    }

    /// Enter on selected row:
    ///   .. (parent) → go up
    ///   dir         → toggle expand
    ///   file        → return path so caller can open
    pub fn toggle_selected(&mut self) -> Option<PathBuf> {
        let node = self.nodes.get(self.selected_idx)?.clone();
        if node.is_parent {
            self.go_up();
            None
        } else if node.is_dir {
            if self.expanded_dirs.contains(&node.path) {
                self.expanded_dirs.remove(&node.path);
            } else {
                self.expanded_dirs.insert(node.path);
            }
            self.refresh();
            None
        } else {
            Some(node.path)
        }
    }

    /// Re-root to the parent directory. Auto-selects the directory we just
    /// left so the user lands on their previous location, not at the top.
    /// Returns false if already at filesystem root.
    pub fn go_up(&mut self) -> bool {
        let old_root = self.root.clone();
        let Some(parent) = self.root.parent().map(|p| p.to_path_buf()) else {
            return false;
        };
        self.root = parent;
        self.expanded_dirs.clear();
        self.refresh();

        if let Some(old_name) = old_root.file_name().and_then(|n| n.to_str()) {
            if let Some(idx) = self
                .nodes
                .iter()
                .position(|n| !n.is_parent && n.is_dir && n.name == old_name)
            {
                self.selected_idx = idx;
                return true;
            }
        }
        self.selected_idx = 0;
        true
    }


}