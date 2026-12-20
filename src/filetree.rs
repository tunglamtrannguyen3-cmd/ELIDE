// src/filetree.rs
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct FileNode {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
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

    /// If selected is a dir, toggle expand/collapse and return None.
    /// If it's a file, return the path so the caller can open it.
    pub fn toggle_selected(&mut self) -> Option<PathBuf> {
        let node = self.nodes.get(self.selected_idx)?.clone();
        if node.is_dir {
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
}