//! Context Diet — kill the re-perception tax. Builds a durable,
//! budget-capped world model of a project (key files, entry points,
//! largest sources) injected at session start instead of re-reading
//! everything. Savings are an estimate (chars/4), labelled as such —
//! never presented as a measured bill.

use std::path::{Path, PathBuf};

const SKIP_DIRS: &[&str] = &[".git", "target", "node_modules", "__pycache__", ".venv"];
const KEY_FILES: &[&str] = &[
    "README.md",
    "AGENTS.md",
    "CLAUDE.md",
    "Cargo.toml",
    "package.json",
    "pyproject.toml",
    "DECISIONS.md",
];

pub struct DietReport {
    pub model: String,
    pub files: usize,
    pub est_tokens_full: usize,
    pub est_tokens_model: usize,
    pub est_tokens_saved: usize,
}

fn scan(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, u64)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if !SKIP_DIRS.contains(&name.as_str()) {
                scan(root, &path, out);
            }
        } else if let Ok(meta) = entry.metadata() {
            let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            out.push((rel, meta.len()));
        }
    }
}

pub fn build_model(root: &Path, budget_chars: usize) -> DietReport {
    let mut files = Vec::new();
    scan(root, root, &mut files);
    files.sort();
    let total: u64 = files.iter().map(|(_, s)| s).sum();
    let root_name = root
        .canonicalize()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_else(|| root.display().to_string());
    let mut lines = vec![
        format!("# World model: {root_name}"),
        format!("Files: {} (skipping build/vendor dirs)", files.len()),
        String::new(),
        "## Key files".to_string(),
    ];
    for (rel, size) in &files {
        let base = rel
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if KEY_FILES.contains(&base.as_str()) {
            lines.push(format!("- {} ({size} bytes)", rel.display()));
            if let Ok(text) = std::fs::read_to_string(root.join(rel)) {
                for head in text.chars().take(600).collect::<String>().lines().take(6) {
                    let head = head.trim();
                    if !head.is_empty() {
                        lines.push(format!(
                            "    {}",
                            head.chars().take(110).collect::<String>()
                        ));
                    }
                }
            }
        }
    }
    lines.push(String::new());
    lines.push("## Largest source files".to_string());
    let mut by_size: Vec<&(PathBuf, u64)> = files.iter().collect();
    by_size.sort_by_key(|(_, s)| std::cmp::Reverse(*s));
    for (rel, size) in by_size.iter().take(15) {
        lines.push(format!("- {} ({size} bytes)", rel.display()));
    }
    let mut model = lines.join("\n");
    if model.len() > budget_chars {
        let cut = model
            .char_indices()
            .take_while(|(i, _)| *i < budget_chars)
            .last()
            .map(|(i, c)| i + c.len_utf8())
            .unwrap_or(0);
        model.truncate(cut);
        if let Some(pos) = model.rfind('\n') {
            model.truncate(pos);
        }
        model.push_str("\n… (budget-capped)");
    }
    let est_full = (total / 4) as usize;
    let est_model = model.len() / 4;
    DietReport {
        files: files.len(),
        est_tokens_full: est_full,
        est_tokens_model: est_model,
        est_tokens_saved: est_full.saturating_sub(est_model),
        model,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_under_budget_key_file_surfaced_savings_labelled_estimate() {
        let dir = std::env::temp_dir().join(format!("crewdiary-diet-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("README.md"), "# Demo project\nHello.\n").unwrap();
        std::fs::write(dir.join("src/main.rs"), "fn main() {}\n".repeat(500)).unwrap();
        let r = build_model(&dir, 600);
        assert!(r.model.len() <= 640, "budget-capped: {}", r.model.len());
        assert!(r.model.contains("README.md"));
        assert!(r.est_tokens_saved > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
