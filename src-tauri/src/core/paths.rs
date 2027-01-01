use std::cell::RefCell;
use std::path::{Component, Path, PathBuf};

thread_local! {
    static EXCLUSIONS: RefCell<Vec<PathBuf>> = RefCell::new(Vec::new());
}

pub fn set_exclusions_from_settings() {
    let list = crate::settings::load().excluded_paths;
    EXCLUSIONS.with(|cell| {
        *cell.borrow_mut() = list
            .into_iter()
            .filter(|p| !p.trim().is_empty())
            .map(PathBuf::from)
            .collect();
    });
}

pub fn is_excluded(path: &Path) -> bool {
    EXCLUSIONS.with(|cell| cell.borrow().iter().any(|root| is_under(path, root)))
}

pub fn app_data_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Revive PC Cleaner")
}

pub fn app_local_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Revive PC Cleaner")
}

pub fn local_app_data() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

pub fn system_root() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Windows"))
}

fn norm_string(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('/', "\\");
    let mut s = raw.trim().to_string();
    while s.ends_with('\\') && !s.ends_with(":\\") && s.len() > 3 {
        s.pop();
    }
    s.to_lowercase()
}

pub fn path_eq(a: &Path, b: &Path) -> bool {
    norm_string(a) == norm_string(b)
}

/// True when `path` is `root` itself or lies inside `root` (case-insensitive on Windows).
pub fn is_under(path: &Path, root: &Path) -> bool {
    let p = norm_string(path);
    let r = norm_string(root);
    if p == r {
        return true;
    }
    if r.ends_with('\\') {
        return p.starts_with(&r);
    }
    p.starts_with(&format!("{r}\\"))
}

pub fn protected_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(sd) = std::env::var_os("SystemDrive") {
        let mut s = PathBuf::from(sd);
        s.push("\\");
        roots.push(s);
    }
    roots.push(PathBuf::from("C:\\"));
    let sys = system_root();
    roots.push(sys.clone());
    roots.push(sys.join("System32"));
    roots.push(sys.join("SysWOW64"));
    roots.push(sys.join("WinSxS"));
    roots.push(sys.join("Sysnative"));
    for var in [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "APPDATA",
        "LOCALAPPDATA",
        "USERPROFILE",
        "TEMP",
        "TMP",
    ] {
        if let Some(v) = std::env::var_os(var) {
            roots.push(PathBuf::from(v));
        }
    }
    roots
}

/// Rejects an operation whose target is itself a protected system root.
/// Descendants are judged by the per-item allowlist validation instead.
pub fn is_protected_target(path: &Path) -> bool {
    protected_roots().iter().any(|r| path_eq(path, r))
}

pub fn has_parent_traversal(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

#[cfg(windows)]
pub fn is_reparse_point(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    std::fs::symlink_metadata(path)
        .map(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn is_reparse_point(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

/// Canonicalize an existing path, or resolve the nearest existing ancestor and
/// re-attach the non-existing tail. Returns None when nothing resolves.
pub fn resolve_path(path: &Path) -> Option<PathBuf> {
    if path.exists() {
        if let Ok(p) = dunce::canonicalize(path) {
            return Some(p);
        }
    }
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = path.to_path_buf();
    loop {
        if let Some(name) = cur.file_name() {
            tail.push(name.to_os_string());
        } else {
            return None;
        }
        let Some(parent) = cur.parent() else {
            return None;
        };
        if parent.as_os_str().is_empty() {
            return None;
        }
        if parent.exists() {
            let mut base = dunce::canonicalize(parent).ok()?;
            for part in tail.iter().rev() {
                base.push(part);
            }
            return Some(base);
        }
        cur = parent.to_path_buf();
    }
}

/// Validates that `path` is a safe deletion/move target inside `allowed_root`.
/// - rejects traversal segments, protected roots, reparse points at the target
/// - resolves symlinks so a link pointing outside the allowed root is refused
/// - refuses the allowed root itself unless `allow_root_itself` is true
pub fn validate_allowed_target(
    path: &Path,
    allowed_root: &Path,
    allow_root_itself: bool,
) -> Result<PathBuf, String> {
    if path.as_os_str().is_empty() {
        return Err("Empty path".into());
    }
    if has_parent_traversal(path) {
        return Err("Path contains traversal segments".into());
    }
    if is_reparse_point(path) {
        return Err("Refusing to operate on a reparse point or symlink".into());
    }
    let root = resolve_path(allowed_root).ok_or_else(|| "Invalid allowed root".to_string())?;
    let resolved = resolve_path(path).ok_or_else(|| "Invalid path".to_string())?;
    if is_protected_target(&resolved) {
        return Err("Refusing to target a protected system location".into());
    }
    if !is_under(&resolved, &root) {
        return Err("Target is outside the allowed root".into());
    }
    if !allow_root_itself && path_eq(&resolved, &root) {
        return Err("Refusing to target the allowed root itself".into());
    }
    Ok(resolved)
}

pub fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    for entry in walkdir::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            let p = e.path();
            !(p != path && is_reparse_point(p))
        })
        .filter_map(Result::ok)
    {
        if entry.file_type().is_file() {
            if let Ok(md) = entry.metadata() {
                total = total.saturating_add(md.len());
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_protected_target() {
        assert!(is_protected_target(&PathBuf::from("C:\\")));
        assert!(is_protected_target(&system_root().join("System32")));
    }

    #[test]
    fn traversal_detection() {
        assert!(has_parent_traversal(Path::new("C:\\Temp\\..\\Windows")));
        assert!(!has_parent_traversal(Path::new("C:\\Temp\\file.txt")));
    }

    #[test]
    fn prefix_matching_is_component_aware() {
        assert!(is_under(Path::new("C:\\Temp\\a"), Path::new("C:\\Temp")));
        assert!(!is_under(Path::new("C:\\Temporary"), Path::new("C:\\Temp")));
        assert!(is_under(Path::new("c:\\temp"), Path::new("C:\\Temp")));
    }

    #[test]
    fn allowed_root_validation() {
        let root = std::env::temp_dir();
        let child = root.join("revive-pc-cleaner-test-file");
        assert!(validate_allowed_target(&child, &root, false).is_ok());
        assert!(validate_allowed_target(&root, &root, false).is_err());
        assert!(validate_allowed_target(&PathBuf::from("C:\\Windows\\win.ini"), &root, false).is_err());
    }
}
