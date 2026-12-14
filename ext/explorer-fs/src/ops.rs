use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::types::{
    ConflictPolicy, DirListing, FileEntry, FileKind, PathSegment, QuickAccessItem, TransferKind,
    TransferPair, TransferResult,
};

#[cfg(windows)]
fn resolve_known_folder(folder_id: &windows::core::GUID) -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};

    let pwstr = unsafe { SHGetKnownFolderPath(folder_id, KF_FLAG_DEFAULT, None) }.ok()?;
    let path_str = unsafe { pwstr.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(pwstr.0.cast())) };
    let trimmed = path_str?.trim().to_owned();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

pub fn resolve_home_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(profile) = resolve_known_folder(&windows::Win32::UI::Shell::FOLDERID_Profile) {
            if profile.is_dir() {
                return profile;
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            return PathBuf::from(profile);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home);
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn quick_access() -> Vec<QuickAccessItem> {
    let home = resolve_home_dir();
    let mut items = vec![QuickAccessItem {
        id: "home".to_owned(),
        label: "Home".to_owned(),
        path: home.to_string_lossy().into_owned(),
    }];

    #[cfg(windows)]
    let resolve_user_folder = |id: &str, fallback_sub: &str| -> Option<PathBuf> {
        use windows::Win32::UI::Shell::{
            FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music,
            FOLDERID_Pictures, FOLDERID_Videos,
        };
        let folder_id = match id {
            "desktop" => Some(&FOLDERID_Desktop),
            "downloads" => Some(&FOLDERID_Downloads),
            "documents" => Some(&FOLDERID_Documents),
            "pictures" => Some(&FOLDERID_Pictures),
            "music" => Some(&FOLDERID_Music),
            "videos" => Some(&FOLDERID_Videos),
            _ => None,
        };
        if let Some(guid) = folder_id {
            if let Some(known) = resolve_known_folder(guid) {
                if known.is_dir() {
                    return Some(known);
                }
            }
        }
        let fallback = home.join(fallback_sub);
        if fallback.is_dir() {
            Some(fallback)
        } else {
            None
        }
    };

    #[cfg(not(windows))]
    let resolve_user_folder = |_id: &str, fallback_sub: &str| -> Option<PathBuf> {
        let fallback = home.join(fallback_sub);
        if fallback.is_dir() {
            Some(fallback)
        } else {
            None
        }
    };

    let candidates = [
        ("desktop", "Desktop", "Desktop"),
        ("downloads", "Downloads", "Downloads"),
        ("documents", "Documents", "Documents"),
        ("pictures", "Pictures", "Pictures"),
        ("music", "Music", "Music"),
        ("videos", "Videos", "Videos"),
    ];
    for (id, label, sub) in candidates {
        if let Some(p) = resolve_user_folder(id, sub) {
            items.push(QuickAccessItem {
                id: id.to_owned(),
                label: label.to_owned(),
                path: p.to_string_lossy().into_owned(),
            });
        }
    }
    items
}

pub fn list_dir(path: &str, show_hidden: bool) -> Result<DirListing, String> {
    let target = PathBuf::from(path);
    let read_dir =
        fs::read_dir(&target).map_err(|e| format!("Could not open \"{path}\": {e}"))?;

    let mut entries = Vec::new();
    for item in read_dir.flatten() {
        let entry_path = item.path();
        let name = item.file_name().to_string_lossy().into_owned();
        let meta = item.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        if is_protected_system_entry(meta.as_ref()) {
            continue;
        }
        let is_hidden = is_entry_hidden(&name, meta.as_ref());

        if !show_hidden && is_hidden {
            continue;
        }

        let size = if is_dir {
            0.0
        } else {
            meta.as_ref().map(|m| m.len() as f64).unwrap_or(0.0)
        };

        let modified_ms = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as f64)
            .unwrap_or(0.0);

        let extension = if is_dir {
            String::new()
        } else {
            entry_path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default()
        };

        let kind = classify_kind(is_dir, &extension);
        let has_custom_icon = has_custom_folder_icon(is_dir, meta.as_ref());

        entries.push(FileEntry {
            name,
            path: entry_path.to_string_lossy().into_owned(),
            is_dir,
            is_hidden,
            size,
            modified_ms,
            extension,
            kind,
            has_custom_icon,
        });
    }

    Ok(DirListing {
        path: normalize_path(&target),
        entries,
    })
}

/// Returns `FileEntry` metadata for each existing path in `paths` (silently skipping missing ones).
pub fn stat_entries(paths: &[String]) -> Vec<FileEntry> {
    let mut entries = Vec::with_capacity(paths.len());
    for raw in paths {
        let p = Path::new(raw);
        let Ok(meta) = fs::metadata(p) else {
            continue;
        };
        let Some(name_os) = p.file_name() else {
            continue;
        };
        let name = name_os.to_string_lossy().into_owned();
        let is_dir = meta.is_dir();
        let is_hidden = is_entry_hidden(&name, Some(&meta));
        let size = if is_dir { 0.0 } else { meta.len() as f64 };
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as f64)
            .unwrap_or(0.0);
        let extension = if is_dir {
            String::new()
        } else {
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default()
        };
        let kind = classify_kind(is_dir, &extension);
        let has_custom_icon = has_custom_folder_icon(is_dir, Some(&meta));
        entries.push(FileEntry {
            name,
            path: p.to_string_lossy().into_owned(),
            is_dir,
            is_hidden,
            size,
            modified_ms,
            extension,
            kind,
            has_custom_icon,
        });
    }
    entries
}

pub fn parent_dir(path: &str) -> Option<String> {
    let p = Path::new(path);
    p.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.to_string_lossy().into_owned())
}

pub fn split_path_segments(path: &str) -> Vec<PathSegment> {
    let p = Path::new(path);
    let mut segments = Vec::new();
    let mut current = PathBuf::new();

    for comp in p.components() {
        match comp {
            Component::Prefix(prefix) => {
                current.push(prefix.as_os_str());
            }
            Component::RootDir => {
                current.push(comp.as_os_str());
                let full = current.to_string_lossy().into_owned();
                let label = full.trim_end_matches(['\\', '/']).to_owned();
                let display = if label.is_empty() { "/".to_owned() } else { label };
                segments.push(PathSegment {
                    label: display,
                    path: full,
                });
            }
            Component::Normal(part) => {
                current.push(part);
                segments.push(PathSegment {
                    label: part.to_string_lossy().into_owned(),
                    path: current.to_string_lossy().into_owned(),
                });
            }
            Component::CurDir | Component::ParentDir => {}
        }
    }

    if segments.is_empty() && !path.is_empty() {
        segments.push(PathSegment {
            label: path.to_owned(),
            path: path.to_owned(),
        });
    }
    segments
}

pub fn create_dir(parent: &str, name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    validate_entry_name(trimmed)?;
    let target = Path::new(parent).join(trimmed);
    if target.exists() {
        return Err(format!("“{trimmed}” already exists."));
    }
    fs::create_dir(&target).map_err(|e| format!("Could not create folder: {e}"))?;
    Ok(target.to_string_lossy().into_owned())
}

pub fn create_file(parent: &str, name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    validate_entry_name(trimmed)?;
    let target = Path::new(parent).join(trimmed);
    if target.exists() {
        return Err(format!("“{trimmed}” already exists."));
    }
    fs::File::create(&target).map_err(|e| format!("Could not create file: {e}"))?;
    Ok(target.to_string_lossy().into_owned())
}

pub fn write_text_file(path: &str, content: &str) -> Result<(), String> {
    fs::write(path, content.as_bytes()).map_err(|e| format!("Could not write \"{path}\": {e}"))
}

pub fn rename_entry(path: &str, new_name: &str) -> Result<String, String> {
    let trimmed = new_name.trim();
    validate_entry_name(trimmed)?;
    let src = Path::new(path);
    let parent = src
        .parent()
        .ok_or_else(|| "Cannot rename a root directory.".to_owned())?;
    let dst = parent.join(trimmed);
    if dst == src {
        return Ok(path.to_owned());
    }
    if dst.exists() {
        return Err(format!("“{trimmed}” already exists."));
    }
    fs::rename(src, &dst).map_err(|e| format!("Could not rename: {e}"))?;
    Ok(dst.to_string_lossy().into_owned())
}

pub fn delete_entries(paths: &[String]) -> Result<u32, String> {
    crate::watch::unwatch_under(paths);
    let mut count = 0u32;
    for p in paths {
        let target = Path::new(p);
        if !target.exists() {
            continue;
        }
        if target.is_dir() {
            fs::remove_dir_all(target).map_err(|e| format!("Could not delete “{p}”: {e}"))?;
        } else {
            fs::remove_file(target).map_err(|e| format!("Could not delete “{p}”: {e}"))?;
        }
        count += 1;
    }
    Ok(count)
}

pub fn copy_entries(sources: &[String], dest_dir: &str) -> Result<u32, String> {
    Ok(copy_entries_detailed(sources, dest_dir)?.len() as u32)
}

pub fn copy_entries_detailed(
    sources: &[String],
    dest_dir: &str,
) -> Result<Vec<TransferPair>, String> {
    legacy_transfer(sources, dest_dir, TransferKind::Copy)
}

pub fn move_entries(sources: &[String], dest_dir: &str) -> Result<u32, String> {
    Ok(move_entries_detailed(sources, dest_dir)?.len() as u32)
}

pub fn move_entries_detailed(
    sources: &[String],
    dest_dir: &str,
) -> Result<Vec<TransferPair>, String> {
    legacy_transfer(sources, dest_dir, TransferKind::Move)
}

// Older count/pair APIs skip missing sources and surface the first error.
fn legacy_transfer(
    sources: &[String],
    dest_dir: &str,
    kind: TransferKind,
) -> Result<Vec<TransferPair>, String> {
    let dest = Path::new(dest_dir);
    if !dest.is_dir() {
        return Err(format!("Destination “{dest_dir}” is not a directory."));
    }
    sources
        .iter()
        .filter(|p| Path::new(p).exists())
        .map(|source| transfer_one(source, dest, kind))
        .collect()
}

pub fn transfer_entries(sources: &[String], dest_dir: &str, kind: TransferKind) -> TransferResult {
    let mut completed = Vec::new();
    let dest = Path::new(dest_dir);
    if !dest.is_dir() {
        return TransferResult {
            completed,
            error: Some(format!("Destination “{dest_dir}” is not a directory.")),
        };
    }
    for source in sources {
        match transfer_one(source, dest, kind) {
            Ok(pair) => completed.push(pair),
            Err(reason) => {
                return TransferResult {
                    completed,
                    error: Some(format!("“{source}”: {reason}")),
                };
            }
        }
    }
    TransferResult {
        completed,
        error: None,
    }
}

fn transfer_one(source: &str, dest: &Path, kind: TransferKind) -> Result<TransferPair, String> {
    let src = Path::new(source);
    let metadata = fs::metadata(src).map_err(|e| e.to_string())?;
    let name = src
        .file_name()
        .ok_or_else(|| format!("Invalid source path: {source}"))?;
    if metadata.is_dir() {
        let parent = dest.canonicalize().map_err(|e| e.to_string())?;
        let original = src.canonicalize().map_err(|e| e.to_string())?;
        if parent.starts_with(original) {
            return Err("Cannot transfer a folder into itself.".to_owned());
        }
    }
    let dst = unique_destination(dest, &name.to_string_lossy());
    match kind {
        TransferKind::Copy => copy_recursive(src, &dst)?,
        TransferKind::Move => move_path_impl(src, &dst)?,
    }
    Ok(TransferPair {
        from: source.to_owned(),
        to: dst.to_string_lossy().into_owned(),
    })
}

static TEMP_REPLACE_COUNTER: AtomicU64 = AtomicU64::new(1);

pub(crate) fn unique_temp_backup(dest_dir: &Path) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    loop {
        let seq = TEMP_REPLACE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = dest_dir.join(format!(".velofiles_replace_tmp_{stamp}_{seq}"));
        if !candidate.exists() {
            return candidate;
        }
    }
}

pub(crate) fn remove_path_impl(path: &Path) -> Result<(), String> {
    if path.is_dir() {
        fs::remove_dir_all(path).map_err(|e| format!("Could not remove “{}”: {e}", path.display()))
    } else {
        fs::remove_file(path).map_err(|e| format!("Could not remove “{}”: {e}", path.display()))
    }
}

pub(crate) fn same_existing_path(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

pub fn transfer_entry_with_policy(
    source: &str,
    dest_dir: &str,
    kind: TransferKind,
    policy: ConflictPolicy,
) -> Result<Option<TransferPair>, String> {
    let dest = Path::new(dest_dir);
    if !dest.is_dir() {
        return Err(format!("Destination “{dest_dir}” is not a directory."));
    }
    let src = Path::new(source);
    let metadata = fs::metadata(src).map_err(|e| e.to_string())?;
    let name = src
        .file_name()
        .ok_or_else(|| format!("Invalid source path: {source}"))?;
    if metadata.is_dir() {
        let parent = dest.canonicalize().map_err(|e| e.to_string())?;
        let original = src.canonicalize().map_err(|e| e.to_string())?;
        if parent.starts_with(original) {
            return Err("Cannot transfer a folder into itself.".to_owned());
        }
    }
    let exact_dst = dest.join(name);
    if !exact_dst.exists() {
        match kind {
            TransferKind::Copy => copy_recursive(src, &exact_dst)?,
            TransferKind::Move => move_path_impl(src, &exact_dst)?,
        }
        return Ok(Some(TransferPair {
            from: source.to_owned(),
            to: exact_dst.to_string_lossy().into_owned(),
        }));
    }

    match policy {
        ConflictPolicy::Skip => Ok(None),
        ConflictPolicy::KeepBoth => {
            let dst = unique_destination(dest, &name.to_string_lossy());
            match kind {
                TransferKind::Copy => copy_recursive(src, &dst)?,
                TransferKind::Move => move_path_impl(src, &dst)?,
            }
            Ok(Some(TransferPair {
                from: source.to_owned(),
                to: dst.to_string_lossy().into_owned(),
            }))
        }
        ConflictPolicy::Overwrite => {
            if same_existing_path(src, &exact_dst) {
                return Err("Cannot overwrite an item with itself.".to_owned());
            }
            let backup = unique_temp_backup(dest);
            fs::rename(&exact_dst, &backup).map_err(|e| {
                format!(
                    "Could not prepare overwrite for “{}”: {e}",
                    exact_dst.display()
                )
            })?;
            let res = match kind {
                TransferKind::Copy => copy_recursive(src, &exact_dst),
                TransferKind::Move => move_path_impl(src, &exact_dst),
            };
            match res {
                Ok(()) => {
                    let _ = remove_path_impl(&backup);
                    Ok(Some(TransferPair {
                        from: source.to_owned(),
                        to: exact_dst.to_string_lossy().into_owned(),
                    }))
                }
                Err(err) => {
                    let _ = fs::rename(&backup, &exact_dst);
                    Err(err)
                }
            }
        }
    }
}

/// Moves `from` to the exact destination path `to` (failing if `to` already exists).
/// Used by Undo/Redo to restore exact original names and locations safely.
pub fn move_exact(from: &str, to: &str) -> Result<(), String> {
    let src = Path::new(from);
    if !src.exists() {
        return Err(format!("“{from}” no longer exists."));
    }
    let dst = Path::new(to);
    if src == dst {
        return Ok(());
    }
    if dst.exists() {
        return Err(format!("Destination “{to}” already exists."));
    }
    if let Some(parent) = dst.parent()
        && !parent.is_dir()
    {
        return Err(format!("Destination folder “{}” does not exist.", parent.display()));
    }
    move_path_impl(src, dst)
}

fn move_path_impl(src: &Path, dst: &Path) -> Result<(), String> {
    match fs::rename(src, dst) {
        Ok(()) => return Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {}
        Err(e) => return Err(format!("Could not move “{}”: {e}", src.display())),
    }
    copy_recursive(src, dst)?;
    let removed = if src.is_dir() {
        fs::remove_dir_all(src)
    } else {
        fs::remove_file(src)
    };
    removed.map_err(|e| {
        format!(
            "Copied to “{}”, but could not finish removing “{}”: {e}",
            dst.display(),
            src.display()
        )
    })
}

pub fn classify_kind(is_dir: bool, ext: &str) -> FileKind {
    if is_dir {
        return FileKind::Folder;
    }
    match ext {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "heic" | "avif" => {
            FileKind::Image
        }
        "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "py" | "go" | "c" | "cc" | "cpp"
        | "h" | "hpp" | "java" | "cs" | "swift" | "kt" | "rb" | "php" | "json" | "toml"
        | "yaml" | "yml" | "xml" | "html" | "css" | "scss" | "sql" | "sh" | "ps1" | "bat"
        | "cmd" | "lock" | "ini" | "cfg" => FileKind::Code,
        "md" | "txt" | "pdf" | "doc" | "docx" | "rtf" | "odt" | "xls" | "xlsx" | "csv" | "ppt"
        | "pptx" | "log" => FileKind::Document,
        "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "7z" | "rar" | "zst" => FileKind::Archive,
        "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "opus" => FileKind::Audio,
        // Video containers. Windows Explorer lists these as video, and third-party codec and
        // thumbnail packs (K-Lite, Icaros, FFmpeg-based providers, ...) register poster providers
        // for many more, so this covers every widely used container family instead of the handful
        // NSH's own `<Video>` renderer can play. Note that `ts` stays a TypeScript file.
        "mp4" | "m4v" | "mov" | "qt" | "mkv" | "mk3d" | "webm" | "avi" | "divx" | "xvid"
        | "wmv" | "asf" | "dvr-ms" | "wtv" | "flv" | "f4v" | "mpg" | "mpeg" | "mpe" | "m1v"
        | "m2v" | "m2p" | "m2t" | "mts" | "m2ts" | "vob" | "evo" | "ogv" | "ogm" | "rm"
        | "rmvb" | "rv" | "3gp" | "3g2" | "amv" | "mxf" | "braw" | "r3d" | "dv" | "hdv"
        | "tod" | "dav" | "h264" | "h265" | "264" | "265" | "hevc" | "avc" | "nsv" | "ivf"
        | "y4m" | "mvi" | "roq" => FileKind::Video,
        "exe" | "msi" | "dll" | "so" | "dylib" | "app" | "bin" | "deb" | "rpm" => {
            FileKind::Executable
        }
        _ => FileKind::File,
    }
}

pub(crate) fn unique_destination(dest_dir: &Path, name: &str) -> PathBuf {
    let initial = dest_dir.join(name);
    if !initial.exists() {
        return initial;
    }
    let path = Path::new(name);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    let ext = path.extension().and_then(|e| e.to_str());

    for n in 1u64.. {
        let candidate_name = match ext {
            Some(e) if !e.is_empty() => {
                if n == 1 {
                    format!("{stem} - Copy.{e}")
                } else {
                    format!("{stem} - Copy ({n}).{e}")
                }
            }
            _ => {
                if n == 1 {
                    format!("{name} - Copy")
                } else {
                    format!("{name} - Copy ({n})")
                }
            }
        };
        let candidate = dest_dir.join(candidate_name);
        if !candidate.exists() {
            return candidate;
        }
    }
    unreachable!("exhausted available copy names")
}

fn copy_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    // Reserve a new destination before writing so cleanup only touches our own output.
    if src.is_dir() {
        fs::create_dir(dst).map_err(|e| format!("Could not create directory: {e}"))?;
        let copied = (|| {
            let entries = fs::read_dir(src).map_err(|e| e.to_string())?;
            for entry in entries {
                let child = entry.map_err(|e| e.to_string())?;
                copy_recursive(&child.path(), &dst.join(child.file_name()))?;
            }
            Ok(())
        })();
        if let Err(err) = copied {
            if let Err(cleanup) = fs::remove_dir_all(dst) {
                return Err(format!(
                    "{err} (also failed to clean up incomplete copy at “{}”: {cleanup})",
                    dst.display()
                ));
            }
            return Err(err);
        }
        Ok(())
    } else {
        fs::File::create_new(dst).map_err(|e| format!("Could not create file: {e}"))?;
        if let Err(e) = fs::copy(src, dst) {
            let base = format!("Could not copy file: {e}");
            if let Err(cleanup) = fs::remove_file(dst) {
                return Err(format!(
                    "{base} (also failed to clean up incomplete copy at “{}”: {cleanup})",
                    dst.display()
                ));
            }
            return Err(base);
        }
        Ok(())
    }
}

fn normalize_path(path: &Path) -> String {
    let s = path.to_string_lossy().into_owned();
    if s.len() > 3 && (s.ends_with('\\') || s.ends_with('/')) {
        s.trim_end_matches(['\\', '/']).to_owned()
    } else {
        s
    }
}

#[cfg(windows)]
fn is_windows_reserved_device_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn validate_entry_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Name cannot be empty.".to_owned());
    }
    if name == "." || name == ".." {
        return Err("Invalid name.".to_owned());
    }
    if name.contains(['/', '\\', '\0']) {
        return Err("Name cannot contain path separators.".to_owned());
    }
    #[cfg(windows)]
    {
        if name
            .chars()
            .any(|c| matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') || (c as u32) < 0x20)
        {
            return Err(
                "Name cannot contain invalid characters (\\ / : * ? \" < > |).".to_owned(),
            );
        }
        if name.ends_with('.') || name.ends_with(' ') {
            return Err("Name cannot end with a space or period.".to_owned());
        }
        if is_windows_reserved_device_name(name) {
            return Err(format!("“{name}” is a reserved device name."));
        }
    }
    Ok(())
}

/// Matches Windows Explorer's "Hide protected operating system files":
/// entries marked with both `FILE_ATTRIBUTE_HIDDEN` (0x2) and `FILE_ATTRIBUTE_SYSTEM` (0x4),
/// such as `desktop.ini`, `Thumbs.db`, `$RECYCLE.BIN`, and `System Volume Information`.
fn is_protected_system_entry(meta: Option<&fs::Metadata>) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
        const SUPER_HIDDEN: u32 = FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM;
        if let Some(m) = meta {
            return (m.file_attributes() & SUPER_HIDDEN) == SUPER_HIDDEN;
        }
    }
    let _ = meta;
    false
}

/// On Windows, Explorer only queries custom folder icons (`desktop.ini`, Known Folders, OneDrive,
/// etc.) for directories carrying `FILE_ATTRIBUTE_READONLY` (0x1) or `FILE_ATTRIBUTE_SYSTEM` (0x4).
/// Checking the already-loaded metadata flags adds zero extra filesystem syscalls.
fn has_custom_folder_icon(is_dir: bool, meta: Option<&fs::Metadata>) -> Option<bool> {
    if !is_dir {
        return None;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_READONLY: u32 = 0x1;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
        if let Some(m) = meta {
            if (m.file_attributes() & (FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_SYSTEM)) != 0 {
                return Some(true);
            }
        }
    }
    let _ = meta;
    None
}

fn is_entry_hidden(name: &str, meta: Option<&fs::Metadata>) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        let _ = name;
        if let Some(m) = meta {
            return (m.file_attributes() & FILE_ATTRIBUTE_HIDDEN) != 0;
        }
        false
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        name.starts_with('.')
    }
}

#[cfg(test)]
mod tests {
    use super::validate_entry_name;

    #[test]
    fn validates_entry_names_including_windows_illegal_characters() {
        assert!(validate_entry_name("report_2026.pdf").is_ok());
        assert!(validate_entry_name("").is_err());
        assert!(validate_entry_name("..").is_err());
        assert!(validate_entry_name("a/b").is_err());
        #[cfg(windows)]
        {
            assert!(validate_entry_name("a:b").unwrap_err().contains("invalid characters"));
            assert!(validate_entry_name("foo*bar").is_err());
            assert!(validate_entry_name("name.").unwrap_err().contains("space or period"));
            assert!(validate_entry_name("CON.txt").unwrap_err().contains("reserved device name"));
        }
    }
}
