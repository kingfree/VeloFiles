//! Cross-platform file system nshm crate (`explorer-fs`).
//!
//! Exports [`FileSystem`] to TSX for directory listing, path utilities,
//! and file/folder CRUD, copy, move, and permanent delete operations.

mod archive;
mod delete_job;
mod folder_size;
mod hardlink;
mod ops;
mod properties;
mod transfer;
mod types;
mod watch;

use nsh_core::prelude::*;

pub use archive::ArchiveFormat;
pub use properties::EntryProperties;
pub use types::{
    ArchiveJobKind, ArchiveJobProgress, ConflictPolicy, DeleteJobProgress, DirListing,
    ExtractConflictItem, ExtractConflictRule, FileEntry, FileKind, FolderSizeEntry,
    FolderSizeJobProgress, HardlinkFailure, HardlinkJobProgress, HardlinkTaskItem, PathSegment,
    QuickAccessItem, TransferJobProgress, TransferJobState, TransferKind, TransferPair,
    TransferPlanItem, TransferResult,
};

/// Exports the `explorer-fs` native module to TSX.
#[native_module("explorer-fs")]
fn native(registry: &mut Registry) {
    registry.module::<FileSystem>();
}

/// Cross-platform file system operations.
#[module]
pub struct FileSystem;

#[module]
impl FileSystem {
    /// Returns the user's home directory path, falling back to the current directory.
    pub fn home_dir() -> String {
        ops::resolve_home_dir().to_string_lossy().into_owned()
    }

    /// Returns the current working directory path.
    pub fn current_dir() -> String {
        std::env::current_dir()
            .unwrap_or_else(|_| ops::resolve_home_dir())
            .to_string_lossy()
            .into_owned()
    }

    /// Returns standard quick-access folders that exist on this machine.
    pub fn quick_access() -> Vec<QuickAccessItem> {
        ops::quick_access()
    }

    /// Lists all files and folders inside `path`.
    pub async fn list_dir(path: String, show_hidden: bool) -> Result<DirListing, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || ops::list_dir(&path, show_hidden))
                .await
                .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            ops::list_dir(&path, show_hidden)
        }
    }

    /// Returns `FileEntry` metadata for each existing path in `paths` (used by Tag virtual views).
    pub async fn stat_entries(paths: Vec<String>) -> Vec<FileEntry> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || ops::stat_entries(&paths))
                .await
                .unwrap_or_default()
        }
        #[cfg(target_arch = "wasm32")]
        {
            ops::stat_entries(&paths)
        }
    }

    /// Returns the parent directory of `path`, or `null` when at a filesystem root.
    pub fn parent_dir(path: String) -> Option<String> {
        ops::parent_dir(&path)
    }

    /// Splits `path` into clickable breadcrumb segments.
    pub fn path_segments(path: String) -> Vec<PathSegment> {
        ops::split_path_segments(&path)
    }

    /// Creates a new folder named `name` inside `parent`, returning its full path.
    pub fn create_dir(parent: String, name: String) -> Result<String, String> {
        ops::create_dir(&parent, &name)
    }

    /// Creates a new empty file named `name` inside `parent`, returning its full path.
    pub fn create_file(parent: String, name: String) -> Result<String, String> {
        ops::create_file(&parent, &name)
    }

    /// Writes UTF-8 text content to `path`, creating or overwriting the file.
    pub fn write_text_file(path: String, content: String) -> Result<(), String> {
        ops::write_text_file(&path, &content)
    }

    /// Renames `path` to `new_name` in the same parent directory, returning the new path.
    pub fn rename_entry(path: String, new_name: String) -> Result<String, String> {
        ops::rename_entry(&path, &new_name)
    }

    /// Permanently deletes all files and folders in `paths`, returning the count removed.
    pub fn delete_entries(paths: Vec<String>) -> Result<u32, String> {
        ops::delete_entries(&paths)
    }

    /// Asynchronously permanently deletes all files and folders in `paths` on a background worker thread.
    pub async fn delete_entries_async(paths: Vec<String>) -> Result<u32, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || ops::delete_entries(&paths))
                .await
                .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            ops::delete_entries(&paths)
        }
    }

    /// Copies each path in `sources` into `dest_dir`, resolving name collisions automatically.
    pub fn copy_entries(sources: Vec<String>, dest_dir: String) -> Result<u32, String> {
        ops::copy_entries(&sources, &dest_dir)
    }

    /// Copies each path in `sources` into `dest_dir`, returning exact `(from, to)` pairs for Undo/Redo.
    pub fn copy_entries_detailed(
        sources: Vec<String>,
        dest_dir: String,
    ) -> Result<Vec<TransferPair>, String> {
        ops::copy_entries_detailed(&sources, &dest_dir)
    }

    /// Moves each path in `sources` into `dest_dir`.
    pub fn move_entries(sources: Vec<String>, dest_dir: String) -> Result<u32, String> {
        ops::move_entries(&sources, &dest_dir)
    }

    /// Moves each path in `sources` into `dest_dir`, returning exact `(from, to)` pairs for Undo/Redo.
    pub fn move_entries_detailed(
        sources: Vec<String>,
        dest_dir: String,
    ) -> Result<Vec<TransferPair>, String> {
        ops::move_entries_detailed(&sources, &dest_dir)
    }

    /// Copies or moves entries, reporting completed paths even if a later entry fails.
    pub fn transfer_entries(
        sources: Vec<String>,
        dest_dir: String,
        kind: TransferKind,
    ) -> TransferResult {
        ops::transfer_entries(&sources, &dest_dir, kind)
    }

    /// Asynchronously copies or moves entries on a background worker thread.
    pub async fn transfer_entries_async(
        sources: Vec<String>,
        dest_dir: String,
        kind: TransferKind,
    ) -> TransferResult {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || ops::transfer_entries(&sources, &dest_dir, kind))
                .await
                .unwrap_or_else(|e| TransferResult {
                    completed: Vec::new(),
                    error: Some(e.to_string()),
                })
        }
        #[cfg(target_arch = "wasm32")]
        {
            ops::transfer_entries(&sources, &dest_dir, kind)
        }
    }

    /// Transfers a single entry into `dest_dir` using an explicit `ConflictPolicy` (`keepBoth`, `overwrite`, `skip`).
    /// Returns `null` when skipped due to a conflict, or the completed `TransferPair`.
    pub fn transfer_entry_with_policy(
        source: String,
        dest_dir: String,
        kind: TransferKind,
        policy: ConflictPolicy,
    ) -> Result<Option<TransferPair>, String> {
        ops::transfer_entry_with_policy(&source, &dest_dir, kind, policy)
    }

    /// Starts an asynchronous chunked copy or move job for `items` into `dest_dir` and returns its `job_id`.
    pub fn start_transfer_job(
        items: Vec<TransferPlanItem>,
        dest_dir: String,
        kind: TransferKind,
    ) -> Result<u32, String> {
        transfer::start_transfer_job(items, dest_dir, kind)
    }

    /// Returns live or final progress and completed pairs for `job_id` (or `null` if released).
    pub fn poll_transfer_job(job_id: u32) -> Option<TransferJobProgress> {
        transfer::poll_transfer_job(job_id)
    }

    /// Pauses an active background transfer job until resumed or cancelled.
    pub fn pause_transfer_job(job_id: u32) {
        transfer::pause_transfer_job(job_id);
    }

    /// Resumes a previously paused background transfer job.
    pub fn resume_transfer_job(job_id: u32) {
        transfer::resume_transfer_job(job_id);
    }

    /// Requests cancellation of an active background transfer job.
    pub fn cancel_transfer_job(job_id: u32) {
        transfer::cancel_transfer_job(job_id);
    }

    /// Cancels if still running and releases memory held by `job_id`.
    pub fn release_transfer_job(job_id: u32) {
        transfer::release_transfer_job(job_id);
    }

    /// Cancels and releases all active background transfer jobs.
    pub fn cancel_all_transfer_jobs() {
        transfer::cancel_all_transfer_jobs();
    }

    /// Moves `from` to the exact target path `to` (failing if `to` already exists).
    pub fn move_exact(from: String, to: String) -> Result<(), String> {
        ops::move_exact(&from, &to)
    }

    /// Asynchronously moves `from` to the exact target path `to` off the UI thread.
    pub async fn move_exact_async(from: String, to: String) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || ops::move_exact(&from, &to))
                .await
                .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            ops::move_exact(&from, &to)
        }
    }

    /// Returns `true` when `path` has a supported archive extension (`.zip`, `.7z`, `.tar`,
    /// `.tar.gz`/`.tgz`, `.tar.bz2`, `.tar.xz`, `.tar.zst`, `.gz`, `.rar`).
    pub fn is_supported_archive(path: String) -> bool {
        archive::is_supported_archive(&path)
    }

    /// Compresses `sources` into an archive of `format` (`zip`, `sevenZ`, `tar`, `tarGz`, `tarXz`)
    /// inside `dest_dir`, returning the created archive path.
    pub async fn compress_entries(
        sources: Vec<String>,
        dest_dir: String,
        format: ArchiveFormat,
        archive_name: Option<String>,
        password: Option<String>,
    ) -> Result<String, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || {
                archive::compress_entries(
                    &sources,
                    &dest_dir,
                    format,
                    archive_name.as_deref(),
                    password.as_deref(),
                )
            })
            .await
            .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            archive::compress_entries(
                &sources,
                &dest_dir,
                format,
                archive_name.as_deref(),
                password.as_deref(),
            )
        }
    }

    /// Compresses `sources` into a `.zip` file inside `dest_dir`, returning the created `.zip` path.
    pub async fn compress_to_zip(sources: Vec<String>, dest_dir: String) -> Result<String, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || archive::compress_to_zip(&sources, &dest_dir))
                .await
                .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            archive::compress_to_zip(&sources, &dest_dir)
        }
    }

    /// Extracts an archive (`.zip`, `.7z`, `.tar.*`, `.gz`, `.rar`) into `dest_dir`
    /// (or into a new subfolder when `into_subfolder` is `true`).
    pub async fn extract_archive(
        archive_path: String,
        dest_dir: String,
        into_subfolder: bool,
        password: Option<String>,
    ) -> Result<String, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || {
                archive::extract_archive(
                    &archive_path,
                    &dest_dir,
                    into_subfolder,
                    password.as_deref(),
                )
            })
            .await
            .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            archive::extract_archive(
                &archive_path,
                &dest_dir,
                into_subfolder,
                password.as_deref(),
            )
        }
    }

    /// Starts an asynchronous background compression job and returns its `job_id`.
    pub fn start_compress_job(
        sources: Vec<String>,
        dest_dir: String,
        format: ArchiveFormat,
        archive_name: Option<String>,
        password: Option<String>,
    ) -> Result<u32, String> {
        archive::start_compress_job(sources, dest_dir, format, archive_name, password)
    }

    /// Inspects an archive against `dest_dir` and returns destination collisions that would occur
    /// when extracting directly into `dest_dir`.
    pub async fn inspect_extract_conflicts(
        archive_path: String,
        dest_dir: String,
        password: Option<String>,
    ) -> Result<Vec<ExtractConflictItem>, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || {
                archive::inspect_extract_conflicts(&archive_path, &dest_dir, password.as_deref())
            })
            .await
            .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            archive::inspect_extract_conflicts(&archive_path, &dest_dir, password.as_deref())
        }
    }

    /// Starts an asynchronous background extraction job and returns its `job_id`.
    pub fn start_extract_job(
        archive_path: String,
        dest_dir: String,
        into_subfolder: bool,
        password: Option<String>,
    ) -> Result<u32, String> {
        archive::start_extract_job(archive_path, dest_dir, into_subfolder, password)
    }

    /// Starts an asynchronous background extraction job with per-entry conflict policies
    /// (`overwrite`, `skip`, `keepBoth`) and returns its `job_id`.
    pub fn start_extract_job_with_conflicts(
        archive_path: String,
        dest_dir: String,
        into_subfolder: bool,
        conflict_rules: Vec<ExtractConflictRule>,
        default_policy: ConflictPolicy,
        password: Option<String>,
    ) -> Result<u32, String> {
        archive::start_extract_job_with_conflicts(
            archive_path,
            dest_dir,
            into_subfolder,
            conflict_rules,
            default_policy,
            password,
        )
    }

    /// Returns live or final progress and output path for an archive job (or `null` if released).
    pub fn poll_archive_job(job_id: u32) -> Option<ArchiveJobProgress> {
        archive::poll_archive_job(job_id)
    }

    /// Requests cancellation of an active background archive job.
    pub fn cancel_archive_job(job_id: u32) {
        archive::cancel_archive_job(job_id);
    }

    /// Cancels if still running and releases memory held by an archive job.
    pub fn release_archive_job(job_id: u32) {
        archive::release_archive_job(job_id);
    }

    /// Cancels and releases all active background archive jobs.
    pub fn cancel_all_archive_jobs() {
        archive::cancel_all_archive_jobs();
    }

    /// Starts an asynchronous background permanent delete job with live progress and cancellation.
    pub fn start_delete_job(paths: Vec<String>) -> u32 {
        delete_job::start_delete_job(paths)
    }

    /// Returns live or final progress for a permanent delete job (or `null` if released).
    pub fn poll_delete_job(job_id: u32) -> Option<DeleteJobProgress> {
        delete_job::poll_delete_job(job_id)
    }

    /// Requests cancellation of an active background permanent delete job.
    pub fn cancel_delete_job(job_id: u32) {
        delete_job::cancel_delete_job(job_id);
    }

    /// Cancels if still running and releases memory held by a permanent delete job.
    pub fn release_delete_job(job_id: u32) {
        delete_job::release_delete_job(job_id);
    }

    /// Cancels and releases all active background permanent delete jobs.
    pub fn cancel_all_delete_jobs() {
        delete_job::cancel_all_delete_jobs();
    }

    /// Lists direct virtual folders and files inside `.zip`, `.7z`, `.3mf`, `.tar.*`, or `.rar` at `inner_dir`.
    pub async fn list_archive_dir(
        archive_path: String,
        inner_dir: String,
        password: Option<String>,
    ) -> Result<DirListing, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || {
                archive::list_archive_dir(&archive_path, &inner_dir, password.as_deref())
            })
            .await
            .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            archive::list_archive_dir(&archive_path, &inner_dir, password.as_deref())
        }
    }

    /// Extracts specific inner file or folder paths from `.zip`, `.7z`, `.3mf`, `.tar.*`, or `.rar` into `dest_dir`.
    pub async fn extract_archive_entries(
        archive_path: String,
        entry_paths: Vec<String>,
        dest_dir: String,
        password: Option<String>,
    ) -> Result<Vec<String>, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || {
                archive::extract_archive_entries(
                    &archive_path,
                    &entry_paths,
                    &dest_dir,
                    password.as_deref(),
                )
            })
            .await
            .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            archive::extract_archive_entries(
                &archive_path,
                &entry_paths,
                &dest_dir,
                password.as_deref(),
            )
        }
    }

    /// Inspects detailed properties (including recursive size/counts for folders).
    pub async fn inspect_properties(path: String) -> Result<EntryProperties, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || properties::inspect_properties(&path))
                .await
                .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            properties::inspect_properties(&path)
        }
    }

    /// Computes the lowercase hex SHA-256 digest of a file.
    pub async fn compute_sha256(path: String) -> Result<String, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || properties::compute_sha256(&path))
                .await
                .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            properties::compute_sha256(&path)
        }
    }

    /// Starts an asynchronous recursive size calculation job for `paths` and returns its `job_id`.
    pub fn start_folder_size_job(paths: Vec<String>) -> u32 {
        folder_size::start_folder_size_job(paths)
    }

    /// Polls progress for a background folder-size job and drains newly finished entries.
    pub fn poll_folder_size_job(job_id: u32) -> Option<FolderSizeJobProgress> {
        folder_size::poll_folder_size_job(job_id)
    }

    /// Requests cancellation of an active background folder-size job.
    pub fn cancel_folder_size_job(job_id: u32) {
        folder_size::cancel_folder_size_job(job_id);
    }

    /// Cancels if still running and releases memory held by a background folder-size job.
    pub fn release_folder_size_job(job_id: u32) {
        folder_size::release_folder_size_job(job_id);
    }

    /// Cancels and releases all active background folder-size jobs.
    pub fn cancel_all_folder_size_jobs() {
        folder_size::cancel_all_folder_size_jobs();
    }

    /// Watches `paths` for live filesystem changes (create, rename, delete, modify).
    pub fn set_watched_dirs(paths: Vec<String>) {
        watch::set_watched_dirs(paths);
    }

    /// Drains and returns normalized paths of watched directories that changed since the last call.
    pub fn take_dir_changes() -> Vec<String> {
        watch::take_dir_changes()
    }

    /// Stops all active directory watchers and releases their OS handles.
    pub fn stop_all_watchers() {
        watch::stop_all_watchers();
    }

    /// Starts an asynchronous safe NTFS hardlink deduplication job with TOCTOU verification and rollback.
    pub fn start_hardlink_dedupe_job(
        items: Vec<HardlinkTaskItem>,
        cloud_roots: Vec<String>,
    ) -> u32 {
        hardlink::start_hardlink_dedupe_job(items, cloud_roots)
    }

    /// Returns live or final progress for a hardlink deduplication job (or `null` if released).
    pub fn poll_hardlink_dedupe_job(job_id: u32) -> Option<HardlinkJobProgress> {
        hardlink::poll_hardlink_dedupe_job(job_id)
    }

    /// Requests cancellation of an active hardlink deduplication job.
    pub fn cancel_hardlink_dedupe_job(job_id: u32) {
        hardlink::cancel_hardlink_dedupe_job(job_id);
    }

    /// Cancels if still running and releases memory held by a hardlink deduplication job.
    pub fn release_hardlink_dedupe_job(job_id: u32) {
        hardlink::release_hardlink_dedupe_job(job_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(tag: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("nsh_fs_test_{tag}_{stamp}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn crud_and_copy_move_work() {
        let root = make_temp_dir("crud");
        let root_str = root.to_string_lossy().into_owned();

        let sub = FileSystem::create_dir(root_str.clone(), "docs".into()).unwrap();
        assert!(Path::new(&sub).is_dir());

        let file = FileSystem::create_file(root_str.clone(), "notes.md".into()).unwrap();
        fs::write(&file, "hello explorer").unwrap();

        let renamed = FileSystem::rename_entry(file, "readme.md".into()).unwrap();
        assert!(Path::new(&renamed).is_file());

        let copied = FileSystem::copy_entries(vec![renamed.clone()], sub.clone()).unwrap();
        assert_eq!(copied, 1);
        assert!(Path::new(&sub).join("readme.md").is_file());

        let copied_again = FileSystem::copy_entries(vec![renamed.clone()], sub.clone()).unwrap();
        assert_eq!(copied_again, 1);
        assert!(Path::new(&sub).join("readme - Copy.md").is_file());

        let moved = FileSystem::move_entries(vec![renamed], sub.clone()).unwrap();
        assert_eq!(moved, 1);

        // Detailed copy/move + exact undo/redo move
        let sub_readme = Path::new(&sub).join("readme.md").to_string_lossy().into_owned();
        let copy_pairs =
            FileSystem::copy_entries_detailed(vec![sub_readme.clone()], root_str.clone()).unwrap();
        assert_eq!(copy_pairs.len(), 1);
        assert!(Path::new(&copy_pairs[0].to).is_file());

        let exact_target = Path::new(&root).join("exact_renamed.md").to_string_lossy().into_owned();
        FileSystem::move_exact(copy_pairs[0].to.clone(), exact_target.clone()).unwrap();
        assert!(Path::new(&exact_target).is_file());
        assert!(!Path::new(&copy_pairs[0].to).exists());

        let removed = FileSystem::delete_entries(vec![root_str]).unwrap();
        assert_eq!(removed, 1);
        assert!(!root.exists());
    }

    #[test]
    fn transfers_report_the_completed_prefix_and_collision_resolved_names() {
        for kind in [TransferKind::Copy, TransferKind::Move] {
            let root = make_temp_dir("partial_transfer");
            let dest = root.join("destination");
            fs::create_dir(&dest).unwrap();
            let path = |name: &str| root.join(name).to_string_lossy().into_owned();
            let sources = vec![path("first.txt"), path("missing"), path("last.txt")];
            fs::write(&sources[0], "first").unwrap();
            fs::write(&sources[2], "last").unwrap();
            fs::write(dest.join("first.txt"), "existing").unwrap();

            let result = FileSystem::transfer_entries(sources.clone(), path("destination"), kind);
            assert!(result.error.unwrap().contains("missing"));
            assert_eq!(result.completed.len(), 1);
            let pair = &result.completed[0];
            assert_eq!(pair.from, sources[0]);
            assert_eq!(Path::new(&pair.to), dest.join("first - Copy.txt"));
            assert_eq!(fs::read_to_string(&pair.to).unwrap(), "first");
            assert_eq!(
                fs::read_to_string(dest.join("first.txt")).unwrap(),
                "existing"
            );
            assert_eq!(
                Path::new(&sources[0]).exists(),
                matches!(kind, TransferKind::Copy)
            );
            assert!(Path::new(&sources[2]).exists());
            assert!(!dest.join("last.txt").exists());
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn transfer_entry_with_policy_handles_overwrite_skip_and_keep_both() {
        for kind in [TransferKind::Copy, TransferKind::Move] {
            let root = make_temp_dir("conflict_policy");
            let src_dir = root.join("src");
            let dst_dir = root.join("dst");
            fs::create_dir_all(&src_dir).unwrap();
            fs::create_dir_all(&dst_dir).unwrap();
            let dst_str = dst_dir.to_string_lossy().into_owned();

            // 1. Skip preserves existing file & keeps source intact
            let skip_src = src_dir.join("skip.txt");
            let skip_dst = dst_dir.join("skip.txt");
            fs::write(&skip_src, "incoming").unwrap();
            fs::write(&skip_dst, "existing").unwrap();
            let skipped = FileSystem::transfer_entry_with_policy(
                skip_src.to_string_lossy().into_owned(),
                dst_str.clone(),
                kind,
                ConflictPolicy::Skip,
            )
            .unwrap();
            assert!(skipped.is_none());
            assert_eq!(fs::read_to_string(&skip_dst).unwrap(), "existing");
            assert!(skip_src.exists());

            // 2. KeepBoth preserves existing and creates "keep - Copy.txt"
            let keep_src = src_dir.join("keep.txt");
            let keep_dst = dst_dir.join("keep.txt");
            fs::write(&keep_src, "incoming-keep").unwrap();
            fs::write(&keep_dst, "existing-keep").unwrap();
            let kept = FileSystem::transfer_entry_with_policy(
                keep_src.to_string_lossy().into_owned(),
                dst_str.clone(),
                kind,
                ConflictPolicy::KeepBoth,
            )
            .unwrap()
            .unwrap();
            assert_eq!(Path::new(&kept.to), dst_dir.join("keep - Copy.txt"));
            assert_eq!(fs::read_to_string(&keep_dst).unwrap(), "existing-keep");
            assert_eq!(fs::read_to_string(&kept.to).unwrap(), "incoming-keep");
            assert_eq!(keep_src.exists(), matches!(kind, TransferKind::Copy));

            // 3. Overwrite replaces both files and folders cleanly with no leftover temp backup
            let ow_src = src_dir.join("replace.txt");
            let ow_dst = dst_dir.join("replace.txt");
            fs::write(&ow_src, "new-content").unwrap();
            fs::write(&ow_dst, "old-content").unwrap();
            let replaced = FileSystem::transfer_entry_with_policy(
                ow_src.to_string_lossy().into_owned(),
                dst_str.clone(),
                kind,
                ConflictPolicy::Overwrite,
            )
            .unwrap()
            .unwrap();
            assert_eq!(Path::new(&replaced.to), ow_dst);
            assert_eq!(fs::read_to_string(&ow_dst).unwrap(), "new-content");
            assert_eq!(ow_src.exists(), matches!(kind, TransferKind::Copy));

            let folder_src = src_dir.join("bundle");
            let folder_dst = dst_dir.join("bundle");
            fs::create_dir_all(&folder_src).unwrap();
            fs::create_dir_all(&folder_dst).unwrap();
            fs::write(folder_src.join("fresh.txt"), "1").unwrap();
            fs::write(folder_dst.join("stale.txt"), "0").unwrap();
            FileSystem::transfer_entry_with_policy(
                folder_src.to_string_lossy().into_owned(),
                dst_str.clone(),
                kind,
                ConflictPolicy::Overwrite,
            )
            .unwrap()
            .unwrap();
            assert!(folder_dst.join("fresh.txt").is_file());
            assert!(!folder_dst.join("stale.txt").exists());
            for entry in fs::read_dir(&dst_dir).unwrap().flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                assert!(!name.starts_with(".velofiles_replace_tmp_"), "temp backup leaked: {name}");
            }

            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn path_segments_splits_cleanly() {
        #[cfg(windows)]
        {
            let segs = ops::split_path_segments(r"F:\repos\nsh-file-explorer");
            assert_eq!(segs.len(), 3);
            assert_eq!(segs[0].label, "F:");
            assert_eq!(segs[0].path, r"F:\");
            assert_eq!(segs[1].label, "repos");
            assert_eq!(segs[2].label, "nsh-file-explorer");
        }
        #[cfg(not(windows))]
        {
            let segs = ops::split_path_segments("/usr/local/bin");
            assert_eq!(segs.len(), 4);
            assert_eq!(segs[0].label, "/");
            assert_eq!(segs[3].label, "bin");
        }
    }

    #[test]
    fn classifies_common_extensions() {
        assert_eq!(ops::classify_kind(true, ""), FileKind::Folder);
        assert_eq!(ops::classify_kind(false, "rs"), FileKind::Code);
        assert_eq!(ops::classify_kind(false, "png"), FileKind::Image);
        assert_eq!(ops::classify_kind(false, "zip"), FileKind::Archive);
        assert_eq!(ops::classify_kind(false, "mp4"), FileKind::Video);
        assert_eq!(ops::classify_kind(false, "mkv"), FileKind::Video);
        assert_eq!(ops::classify_kind(false, "rmvb"), FileKind::Video);
        assert_eq!(ops::classify_kind(false, "m2ts"), FileKind::Video);
        // MPEG transport streams share the extension with TypeScript sources.
        assert_eq!(ops::classify_kind(false, "ts"), FileKind::Code);
        assert_eq!(ops::classify_kind(false, "unknown"), FileKind::File);
    }

    #[test]
    fn zip_compress_extract_and_properties_work() {
        let root = make_temp_dir("archive_props");
        let src_dir = root.join("sample");
        fs::create_dir_all(src_dir.join("nested")).unwrap();
        let f1 = src_dir.join("hello.txt");
        let f2 = src_dir.join("nested").join("note.md");
        fs::write(&f1, b"hello").unwrap();
        fs::write(&f2, b"world!").unwrap();

        // Compress folder to ZIP
        let zip_path = archive::compress_to_zip(
            &[src_dir.to_string_lossy().into_owned()],
            &root.to_string_lossy(),
        )
        .unwrap();
        assert!(Path::new(&zip_path).is_file());
        assert!(archive::is_supported_archive(&zip_path));
        assert!(archive::is_supported_archive("backup.tar.gz"));
        assert!(archive::is_supported_archive("data.7z"));
        assert!(archive::is_supported_archive("pkg.rar"));

        // Extract ZIP into subfolder
        let out_dir = root.join("extracted");
        fs::create_dir_all(&out_dir).unwrap();
        let target =
            archive::extract_archive(&zip_path, &out_dir.to_string_lossy(), true, None).unwrap();
        assert_eq!(
            fs::read_to_string(Path::new(&target).join("sample").join("hello.txt")).unwrap(),
            "hello"
        );
        assert_eq!(
            fs::read_to_string(
                Path::new(&target)
                    .join("sample")
                    .join("nested")
                    .join("note.md")
            )
            .unwrap(),
            "world!"
        );

        // Also test multi-format compress + extract (.7z, .tar.gz, .tar.xz)
        for fmt in [
            ArchiveFormat::SevenZ,
            ArchiveFormat::Tar,
            ArchiveFormat::TarGz,
            ArchiveFormat::TarXz,
        ] {
            let arc = archive::compress_entries(
                &[src_dir.to_string_lossy().into_owned()],
                &root.to_string_lossy(),
                fmt,
                Some("multi_test"),
                None,
            )
            .unwrap();
            assert!(Path::new(&arc).is_file());
            let dest =
                archive::extract_archive(&arc, &out_dir.to_string_lossy(), true, None).unwrap();
            assert_eq!(
                fs::read_to_string(Path::new(&dest).join("sample").join("hello.txt")).unwrap(),
                "hello"
            );
        }

        // Properties & SHA-256
        let props = properties::inspect_properties(&src_dir.to_string_lossy()).unwrap();
        assert!(props.is_dir);
        assert_eq!(props.file_count, 2);
        assert_eq!(props.folder_count, 1);
        assert_eq!(props.total_bytes, 11.0);

        let sha = properties::compute_sha256(&f1.to_string_lossy()).unwrap();
        assert_eq!(
            sha,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn watches_directory_changes_and_releases_handle_on_stop() {
        let dir = make_temp_dir("watch");
        let dir_str = dir.to_string_lossy().into_owned();
        let expected_key = dir_str.replace('/', "\\").trim_end_matches('\\').to_lowercase();

        FileSystem::stop_all_watchers();
        let _ = FileSystem::take_dir_changes();
        FileSystem::set_watched_dirs(vec![dir_str.clone()]);

        // Give the watcher thread a brief moment to arm ReadDirectoryChangesW.
        std::thread::sleep(std::time::Duration::from_millis(40));

        let probe = dir.join("live_probe.txt");
        fs::write(&probe, "hello live watch").unwrap();

        let mut detected = false;
        for _ in 0..30 {
            let changes = FileSystem::take_dir_changes();
            if changes.iter().any(|c| c == &expected_key) {
                detected = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert!(detected, "expected ReadDirectoryChangesW to detect file creation");

        // Stopping watchers must release the directory handle immediately so removal succeeds.
        FileSystem::stop_all_watchers();
        fs::remove_dir_all(&dir).expect("watched directory handle should be released on stop");
    }

    #[test]
    fn background_transfer_job_streams_progress_and_respects_policies() {
        let root = make_temp_dir("bg_transfer");
        let src_dir = root.join("src");
        let dst_dir = root.join("dst");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&dst_dir).unwrap();

        let big_src = src_dir.join("large.bin");
        let big_data = vec![0x5Au8; 1024 * 1024 * 2];
        fs::write(&big_src, &big_data).unwrap();

        let skip_src = src_dir.join("skip.txt");
        let skip_dst = dst_dir.join("skip.txt");
        fs::write(&skip_src, "new").unwrap();
        fs::write(&skip_dst, "old").unwrap();

        let ow_src = src_dir.join("ow.txt");
        let ow_dst = dst_dir.join("ow.txt");
        fs::write(&ow_src, "updated-content").unwrap();
        fs::write(&ow_dst, "stale").unwrap();

        let kb_src = src_dir.join("dup.txt");
        let kb_dst = dst_dir.join("dup.txt");
        fs::write(&kb_src, "dup-new").unwrap();
        fs::write(&kb_dst, "dup-old").unwrap();

        let items = vec![
            TransferPlanItem {
                source: big_src.to_string_lossy().into_owned(),
                policy: ConflictPolicy::KeepBoth,
            },
            TransferPlanItem {
                source: skip_src.to_string_lossy().into_owned(),
                policy: ConflictPolicy::Skip,
            },
            TransferPlanItem {
                source: ow_src.to_string_lossy().into_owned(),
                policy: ConflictPolicy::Overwrite,
            },
            TransferPlanItem {
                source: kb_src.to_string_lossy().into_owned(),
                policy: ConflictPolicy::KeepBoth,
            },
        ];

        let job_id = FileSystem::start_transfer_job(
            items,
            dst_dir.to_string_lossy().into_owned(),
            TransferKind::Copy,
        )
        .unwrap();

        let final_snap = loop {
            let snap = FileSystem::poll_transfer_job(job_id).unwrap();
            if snap.state != TransferJobState::Running {
                break snap;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        FileSystem::release_transfer_job(job_id);
        assert!(FileSystem::poll_transfer_job(job_id).is_none());

        assert_eq!(final_snap.state, TransferJobState::Done);
        assert!(final_snap.error.is_none());
        assert_eq!(final_snap.total_items, 4);
        assert_eq!(final_snap.processed_items, 4);
        assert_eq!(final_snap.skipped_count, 1);
        assert_eq!(final_snap.completed.len(), 3);
        assert_eq!(final_snap.overwritten_destinations.len(), 1);
        assert!(final_snap.transferred_bytes >= big_data.len() as f64);

        assert_eq!(fs::read(dst_dir.join("large.bin")).unwrap().len(), big_data.len());
        assert_eq!(fs::read_to_string(&skip_dst).unwrap(), "old");
        assert_eq!(fs::read_to_string(&ow_dst).unwrap(), "updated-content");
        assert_eq!(fs::read_to_string(dst_dir.join("dup - Copy.txt")).unwrap(), "dup-new");

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn background_transfer_job_cancels_cleanly_and_restores_overwritten_target() {
        let root = make_temp_dir("bg_cancel");
        let src_dir = root.join("src");
        let dst_dir = root.join("dst");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&dst_dir).unwrap();

        let large_src = src_dir.join("huge.bin");
        let payload = vec![0x33u8; 24 * 1024 * 1024];
        fs::write(&large_src, &payload).unwrap();

        let existing_dst = dst_dir.join("huge.bin");
        fs::write(&existing_dst, "keep-me-intact").unwrap();

        let job_id = FileSystem::start_transfer_job(
            vec![TransferPlanItem {
                source: large_src.to_string_lossy().into_owned(),
                policy: ConflictPolicy::Overwrite,
            }],
            dst_dir.to_string_lossy().into_owned(),
            TransferKind::Copy,
        )
        .unwrap();

        FileSystem::cancel_transfer_job(job_id);

        let final_snap = loop {
            let snap = FileSystem::poll_transfer_job(job_id).unwrap();
            if snap.state != TransferJobState::Running {
                break snap;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        FileSystem::release_transfer_job(job_id);

        assert!(
            matches!(
                final_snap.state,
                TransferJobState::Cancelled | TransferJobState::Done
            ),
            "unexpected state: {:?}",
            final_snap.error
        );
        if final_snap.state == TransferJobState::Cancelled {
            assert_eq!(
                fs::read_to_string(&existing_dst).unwrap(),
                "keep-me-intact"
            );
        }
        for entry in fs::read_dir(&dst_dir).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            assert!(!name.starts_with(".velofiles_replace_tmp_"), "leaked tmp: {name}");
        }

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn background_transfer_job_pauses_resumes_and_cancels_while_paused() {
        let root = make_temp_dir("bg_pause_resume");
        let src_dir = root.join("src");
        let dst_dir = root.join("dst");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&dst_dir).unwrap();

        let large_src = src_dir.join("payload.bin");
        let payload = vec![0x5Au8; 16 * 1024 * 1024];
        fs::write(&large_src, &payload).unwrap();

        // 1. Pause then resume to completion.
        let job_id = FileSystem::start_transfer_job(
            vec![TransferPlanItem {
                source: large_src.to_string_lossy().into_owned(),
                policy: ConflictPolicy::KeepBoth,
            }],
            dst_dir.to_string_lossy().into_owned(),
            TransferKind::Copy,
        )
        .unwrap();

        FileSystem::pause_transfer_job(job_id);
        let paused_snap = FileSystem::poll_transfer_job(job_id).unwrap();
        assert!(
            matches!(
                paused_snap.state,
                TransferJobState::Paused | TransferJobState::Done
            ),
            "expected Paused or Done, got {:?}",
            paused_snap.state
        );

        if paused_snap.state == TransferJobState::Paused {
            let bytes_at_pause = paused_snap.transferred_bytes;
            std::thread::sleep(std::time::Duration::from_millis(30));
            let still_paused = FileSystem::poll_transfer_job(job_id).unwrap();
            assert_eq!(still_paused.state, TransferJobState::Paused);
            assert!(
                still_paused.transferred_bytes - bytes_at_pause <= (512 * 1024) as f64,
                "transfer kept advancing while paused"
            );
            FileSystem::resume_transfer_job(job_id);
        }

        let done_snap = loop {
            let snap = FileSystem::poll_transfer_job(job_id).unwrap();
            if snap.state != TransferJobState::Running && snap.state != TransferJobState::Paused {
                break snap;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        FileSystem::release_transfer_job(job_id);
        assert_eq!(done_snap.state, TransferJobState::Done);
        assert_eq!(fs::metadata(dst_dir.join("payload.bin")).unwrap().len(), payload.len() as u64);

        // 2. Cancel while paused must wake worker immediately without deadlocking.
        let dst_dir2 = root.join("dst2");
        fs::create_dir_all(&dst_dir2).unwrap();
        let job_id2 = FileSystem::start_transfer_job(
            vec![TransferPlanItem {
                source: large_src.to_string_lossy().into_owned(),
                policy: ConflictPolicy::KeepBoth,
            }],
            dst_dir2.to_string_lossy().into_owned(),
            TransferKind::Copy,
        )
        .unwrap();

        FileSystem::pause_transfer_job(job_id2);
        std::thread::sleep(std::time::Duration::from_millis(15));
        FileSystem::cancel_transfer_job(job_id2);

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let final_snap2 = loop {
            let snap = FileSystem::poll_transfer_job(job_id2).unwrap();
            if snap.state != TransferJobState::Running && snap.state != TransferJobState::Paused {
                break snap;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "cancelled paused transfer job deadlocked"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        FileSystem::release_transfer_job(job_id2);
        assert!(matches!(
            final_snap2.state,
            TransferJobState::Cancelled | TransferJobState::Done
        ));

        fs::remove_dir_all(&root).unwrap();
    }

    fn make_pseudo_random_bytes(len: usize, seed: u32) -> Vec<u8> {
        let mut out = vec![0u8; len];
        let mut state = seed;
        for chunk in out.chunks_exact_mut(4) {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            chunk.copy_from_slice(&state.to_le_bytes());
        }
        out
    }

    #[test]
    fn background_archive_jobs_stream_progress_across_formats() {
        let root = make_temp_dir("bg_archive_formats");
        let src_dir = root.join("payload");
        let out_dir = root.join("out");
        let extract_root = root.join("extracted");
        fs::create_dir_all(src_dir.join("nested")).unwrap();
        fs::create_dir_all(&out_dir).unwrap();
        fs::create_dir_all(&extract_root).unwrap();

        let big_payload = vec![0x42u8; 512 * 1024];
        fs::write(src_dir.join("alpha.bin"), &big_payload).unwrap();
        fs::write(src_dir.join("nested").join("beta.txt"), "hello archive progress").unwrap();

        for (idx, fmt) in [
            ArchiveFormat::Zip,
            ArchiveFormat::SevenZ,
            ArchiveFormat::TarGz,
        ]
        .into_iter()
        .enumerate()
        {
            let name = format!("bundle_{idx}");
            let comp_id = FileSystem::start_compress_job(
                vec![src_dir.to_string_lossy().into_owned()],
                out_dir.to_string_lossy().into_owned(),
                fmt,
                Some(name),
                None,
            )
            .unwrap();

            let comp_snap = loop {
                let snap = FileSystem::poll_archive_job(comp_id).unwrap();
                assert_eq!(snap.kind, ArchiveJobKind::Compress);
                if snap.state != TransferJobState::Running {
                    break snap;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            };
            FileSystem::release_archive_job(comp_id);
            assert!(FileSystem::poll_archive_job(comp_id).is_none());
            assert_eq!(comp_snap.state, TransferJobState::Done);
            assert!(comp_snap.error.is_none());
            assert!(comp_snap.processed_bytes > 0.0);
            let archive_path = comp_snap.output_path.expect("compress output path missing");
            assert!(Path::new(&archive_path).is_file());

            let ext_dest = extract_root.join(format!("ext_{idx}"));
            fs::create_dir_all(&ext_dest).unwrap();
            let ext_id = FileSystem::start_extract_job(
                archive_path,
                ext_dest.to_string_lossy().into_owned(),
                true,
                None,
            )
            .unwrap();

            let ext_snap = loop {
                let snap = FileSystem::poll_archive_job(ext_id).unwrap();
                assert_eq!(snap.kind, ArchiveJobKind::Extract);
                if snap.state != TransferJobState::Running {
                    break snap;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            };
            FileSystem::release_archive_job(ext_id);
            assert_eq!(ext_snap.state, TransferJobState::Done);
            assert!(ext_snap.error.is_none());
            assert!(ext_snap.processed_bytes > 0.0);
            let final_dir = PathBuf::from(ext_snap.output_path.expect("extract output missing"));
            assert_eq!(
                fs::read(final_dir.join("payload").join("alpha.bin")).unwrap().len(),
                big_payload.len()
            );
            assert_eq!(
                fs::read_to_string(final_dir.join("payload").join("nested").join("beta.txt"))
                    .unwrap(),
                "hello archive progress"
            );
        }

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn background_archive_compress_and_extract_cancel_cleanly() {
        let root = make_temp_dir("bg_archive_cancel");
        let src_dir = root.join("src");
        let out_dir = root.join("out");
        let ext_dir = root.join("ext");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&out_dir).unwrap();
        fs::create_dir_all(&ext_dir).unwrap();

        // 1. Compress ~4 MB pseudo-random payload as .7z and cancel immediately
        let rand_file = src_dir.join("noise.bin");
        fs::write(&rand_file, make_pseudo_random_bytes(4 * 1024 * 1024, 0xCAFE_BABE)).unwrap();

        let comp_id = FileSystem::start_compress_job(
            vec![rand_file.to_string_lossy().into_owned()],
            out_dir.to_string_lossy().into_owned(),
            ArchiveFormat::SevenZ,
            Some("cancelled_pack".to_owned()),
            None,
        )
        .unwrap();
        FileSystem::cancel_archive_job(comp_id);

        let comp_snap = loop {
            let snap = FileSystem::poll_archive_job(comp_id).unwrap();
            if snap.state != TransferJobState::Running {
                break snap;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        FileSystem::release_archive_job(comp_id);
        assert!(
            matches!(
                comp_snap.state,
                TransferJobState::Cancelled | TransferJobState::Done
            ),
            "unexpected compress state: {:?}",
            comp_snap.error
        );
        if comp_snap.state == TransferJobState::Cancelled {
            assert!(!out_dir.join("cancelled_pack.7z").exists());
        }

        // 2. Build a ZIP with several 2 MB files and cancel subfolder extraction
        for i in 0..4u32 {
            fs::write(
                src_dir.join(format!("part_{i}.bin")),
                make_pseudo_random_bytes(2 * 1024 * 1024, 100 + i),
            )
            .unwrap();
        }
        let zip_path = archive::compress_entries(
            &[src_dir.to_string_lossy().into_owned()],
            &out_dir.to_string_lossy(),
            ArchiveFormat::Zip,
            Some("multi_part"),
            None,
        )
        .unwrap();

        let ext_id = FileSystem::start_extract_job(
            zip_path,
            ext_dir.to_string_lossy().into_owned(),
            true,
            None,
        )
        .unwrap();
        FileSystem::cancel_archive_job(ext_id);

        let ext_snap = loop {
            let snap = FileSystem::poll_archive_job(ext_id).unwrap();
            if snap.state != TransferJobState::Running {
                break snap;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        FileSystem::release_archive_job(ext_id);
        assert!(
            matches!(
                ext_snap.state,
                TransferJobState::Cancelled | TransferJobState::Done
            ),
            "unexpected extract state: {:?}",
            ext_snap.error
        );
        if ext_snap.state == TransferJobState::Cancelled {
            assert!(!ext_dir.join("multi_part").exists());
        }

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn folder_size_job_computes_nested_sizes_and_cancels_cleanly() {
        let root = make_temp_dir("folder_size");
        let empty_dir = root.join("empty");
        let populated_dir = root.join("populated");
        let nested_dir = populated_dir.join("deep").join("leaf");
        fs::create_dir_all(&empty_dir).unwrap();
        fs::create_dir_all(&nested_dir).unwrap();

        fs::write(populated_dir.join("a.bin"), vec![1u8; 1500]).unwrap();
        fs::write(nested_dir.join("b.bin"), vec![2u8; 250]).unwrap();

        let job_id = FileSystem::start_folder_size_job(vec![
            empty_dir.to_string_lossy().into_owned(),
            populated_dir.to_string_lossy().into_owned(),
        ]);

        let mut collected = Vec::new();
        loop {
            let snap = FileSystem::poll_folder_size_job(job_id).unwrap();
            collected.extend(snap.newly_completed);
            // Subsequent poll without new completions drains empty.
            if snap.done {
                let drained = FileSystem::poll_folder_size_job(job_id).unwrap();
                assert!(drained.newly_completed.is_empty());
                assert!(!drained.cancelled);
                assert_eq!(drained.completed_folders, 2);
                assert_eq!(drained.total_folders, 2);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        FileSystem::release_folder_size_job(job_id);
        assert!(FileSystem::poll_folder_size_job(job_id).is_none());

        assert_eq!(collected.len(), 2);
        let empty_entry = collected
            .iter()
            .find(|e| Path::new(&e.path) == empty_dir)
            .unwrap();
        assert_eq!(empty_entry.bytes, 0.0);
        assert_eq!(empty_entry.file_count, 0);

        let pop_entry = collected
            .iter()
            .find(|e| Path::new(&e.path) == populated_dir)
            .unwrap();
        assert_eq!(pop_entry.bytes, 1750.0);
        assert_eq!(pop_entry.file_count, 2);

        // Cancellation leaves clean state and releases cleanly
        let many_dir = root.join("many");
        fs::create_dir_all(&many_dir).unwrap();
        for i in 0..80u32 {
            fs::write(many_dir.join(format!("f_{i}.txt")), "payload").unwrap();
        }
        let cancel_id = FileSystem::start_folder_size_job(vec![
            many_dir.to_string_lossy().into_owned(),
            populated_dir.to_string_lossy().into_owned(),
        ]);
        FileSystem::cancel_folder_size_job(cancel_id);
        loop {
            let snap = FileSystem::poll_folder_size_job(cancel_id).unwrap();
            if snap.done {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        FileSystem::release_folder_size_job(cancel_id);
        assert!(FileSystem::poll_folder_size_job(cancel_id).is_none());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn lists_archive_virtual_dirs_and_extracts_selected_entries() {
        let root = make_temp_dir("archive_vfs");
        let src_dir = root.join("src");
        let dir_3d = src_dir.join("3D");
        let dir_meta = src_dir.join("Metadata");
        fs::create_dir_all(&dir_3d).unwrap();
        fs::create_dir_all(&dir_meta).unwrap();

        fs::write(dir_3d.join("3dmodel.model"), "<model><metadata name=\"Title\">Bench</metadata></model>").unwrap();
        fs::write(dir_meta.join("plate_1.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        fs::write(dir_meta.join("slice_info.config"), "printer=Bambu").unwrap();
        fs::write(src_dir.join("readme.txt"), "root note").unwrap();

        let sources = vec![
            dir_3d.to_string_lossy().into_owned(),
            dir_meta.to_string_lossy().into_owned(),
            src_dir.join("readme.txt").to_string_lossy().into_owned(),
        ];

        for (fmt, name, is_3mf) in [
            (ArchiveFormat::Zip, "pack", false),
            (ArchiveFormat::SevenZ, "pack7", false),
            (ArchiveFormat::Tar, "packtar", false),
            (ArchiveFormat::TarGz, "packtgz", false),
            (ArchiveFormat::TarXz, "packtxz", false),
            (ArchiveFormat::Zip, "model", true),
        ] {
            let mut archive_path = archive::compress_entries(
                &sources,
                &root.to_string_lossy(),
                fmt,
                Some(name),
                None,
            )
            .unwrap();
            if is_3mf {
                let renamed = root.join("model.3mf");
                fs::rename(&archive_path, &renamed).unwrap();
                archive_path = renamed.to_string_lossy().into_owned();
                assert!(archive::is_supported_archive(&archive_path));
            }

            let root_list = archive::list_archive_dir(&archive_path, "", None).unwrap();
            let root_names: Vec<&str> = root_list.entries.iter().map(|e| e.name.as_str()).collect();
            assert_eq!(root_names, vec!["3D", "Metadata", "readme.txt"]);
            assert!(root_list.entries[0].is_dir);
            assert!(!root_list.entries[2].is_dir);

            let meta_list = archive::list_archive_dir(&archive_path, "Metadata", None).unwrap();
            let meta_names: Vec<&str> = meta_list.entries.iter().map(|e| e.name.as_str()).collect();
            assert_eq!(meta_names, vec!["plate_1.png", "slice_info.config"]);

            // Selective extraction of a single nested file
            let single_out = root.join(format!("out_single_{name}_{is_3mf}"));
            fs::create_dir_all(&single_out).unwrap();
            let created = archive::extract_archive_entries(
                &archive_path,
                &["Metadata/slice_info.config".to_owned()],
                &single_out.to_string_lossy(),
                None,
            )
            .unwrap();
            assert_eq!(created.len(), 1);
            assert_eq!(
                fs::read_to_string(single_out.join("slice_info.config")).unwrap(),
                "printer=Bambu"
            );

            // Selective extraction of a subfolder
            let dir_out = root.join(format!("out_dir_{name}_{is_3mf}"));
            fs::create_dir_all(&dir_out).unwrap();
            let created_dirs = archive::extract_archive_entries(
                &archive_path,
                &["3D".to_owned()],
                &dir_out.to_string_lossy(),
                None,
            )
            .unwrap();
            assert_eq!(created_dirs.len(), 1);
            assert!(dir_out.join("3D").join("3dmodel.model").is_file());

            if is_3mf {
                let full_out = root.join("out_full_3mf");
                fs::create_dir_all(&full_out).unwrap();
                archive::extract_archive(&archive_path, &full_out.to_string_lossy(), true, None)
                    .unwrap();
                assert!(full_out.join("model").join("3D").join("3dmodel.model").is_file());
            }
        }

        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn list_dir_hides_protected_os_files_even_when_show_hidden_is_true() {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetFileAttributesW(lp_file_name: *const u16, dw_file_attributes: u32) -> i32;
        }
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;

        let set_attrs = |p: &std::path::Path, attrs: u32| {
            let wide: Vec<u16> = p.as_os_str().encode_wide().chain(Some(0)).collect();
            let ok = unsafe { SetFileAttributesW(wide.as_ptr(), attrs) };
            assert_ne!(ok, 0, "SetFileAttributesW failed for {}", p.display());
        };

        let root = make_temp_dir("protected_os_files");
        let normal = root.join("photo.jpg");
        let dot_dir = root.join(".cargo");
        let hidden_only = root.join("secret.txt");
        let desktop_ini = root.join("desktop.ini");
        let system_only = root.join("Pictures");

        fs::write(&normal, "img").unwrap();
        fs::create_dir(&dot_dir).unwrap();
        fs::write(&hidden_only, "hidden").unwrap();
        fs::write(&desktop_ini, "[.ShellClassInfo]\r\n").unwrap();
        fs::create_dir(&system_only).unwrap();

        set_attrs(&hidden_only, FILE_ATTRIBUTE_HIDDEN);
        set_attrs(&desktop_ini, FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM);
        set_attrs(&system_only, FILE_ATTRIBUTE_SYSTEM);

        let root_str = root.to_string_lossy().into_owned();

        let without_hidden = ops::list_dir(&root_str, false).unwrap();
        let names_off: Vec<&str> = without_hidden.entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names_off.contains(&"photo.jpg"));
        assert!(names_off.contains(&".cargo"));
        assert!(names_off.contains(&"Pictures"));
        assert!(!names_off.contains(&"secret.txt"));
        assert!(!names_off.contains(&"desktop.ini"));

        let with_hidden = ops::list_dir(&root_str, true).unwrap();
        let names_on: Vec<&str> = with_hidden.entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names_on.contains(&"photo.jpg"));
        assert!(names_on.contains(&".cargo"));
        assert!(names_on.contains(&"Pictures"));
        assert!(names_on.contains(&"secret.txt"));
        assert!(!names_on.contains(&"desktop.ini"));
        assert!(
            !with_hidden
                .entries
                .iter()
                .find(|e| e.name == ".cargo")
                .unwrap()
                .is_hidden
        );
        assert!(
            with_hidden
                .entries
                .iter()
                .find(|e| e.name == "secret.txt")
                .unwrap()
                .is_hidden
        );

        // Clear attributes before cleanup so remove_dir_all always succeeds cleanly.
        const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
        set_attrs(&hidden_only, FILE_ATTRIBUTE_NORMAL);
        set_attrs(&desktop_ini, FILE_ATTRIBUTE_NORMAL);
        set_attrs(&system_only, FILE_ATTRIBUTE_NORMAL);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn delete_job_removes_nested_directory_with_progress() {
        let root = make_temp_dir("delete_job_progress");
        let target = root.join("nested_dir");
        let sub = target.join("sub");
        fs::create_dir_all(&sub).unwrap();
        fs::write(target.join("a.bin"), vec![1u8; 1024]).unwrap();
        fs::write(sub.join("b.bin"), vec![2u8; 2048]).unwrap();

        let target_str = target.to_string_lossy().into_owned();
        let job_id = FileSystem::start_delete_job(vec![target_str.clone()]);

        let mut final_snap = None;
        for _ in 0..200 {
            let snap = FileSystem::poll_delete_job(job_id).unwrap();
            if snap.state != TransferJobState::Running {
                final_snap = Some(snap);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        FileSystem::release_delete_job(job_id);

        let snap = final_snap.expect("delete job should finish");
        assert_eq!(snap.state, TransferJobState::Done);
        assert_eq!(snap.total_items, 4);
        assert_eq!(snap.processed_items, 4);
        assert_eq!(snap.total_bytes, 3072.0);
        assert_eq!(snap.deleted_bytes, 3072.0);
        assert_eq!(snap.removed_top_level, vec![target_str]);
        assert!(!target.exists());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn extract_conflicts_inspect_and_apply_skip_keep_both_overwrite() {
        let root = make_temp_dir("extract_conflicts");
        let stage = root.join("stage");
        let nested = stage.join("docs");
        fs::create_dir_all(&nested).unwrap();
        let a_src = stage.join("alpha.txt");
        let b_src = nested.join("beta.txt");
        let c_src = stage.join("fresh.txt");
        fs::write(&a_src, "NEW-ALPHA").unwrap();
        fs::write(&b_src, "NEW-BETA").unwrap();
        fs::write(&c_src, "NEW-FRESH").unwrap();

        let sources = vec![
            a_src.to_string_lossy().into_owned(),
            nested.to_string_lossy().into_owned(),
            c_src.to_string_lossy().into_owned(),
        ];

        for (fmt, name) in [
            (ArchiveFormat::Zip, "pack_zip"),
            (ArchiveFormat::SevenZ, "pack_7z"),
            (ArchiveFormat::TarGz, "pack_tgz"),
        ] {
            let archive_path = archive::compress_entries(
                &sources,
                &root.to_string_lossy(),
                fmt,
                Some(name),
                None,
            )
            .unwrap();

            let dest = root.join(format!("dest_{name}"));
            fs::create_dir_all(dest.join("docs")).unwrap();
            fs::write(dest.join("alpha.txt"), "OLD-ALPHA").unwrap();
            fs::write(dest.join("docs").join("beta.txt"), "OLD-BETA").unwrap();

            let conflicts = archive::inspect_extract_conflicts(
                &archive_path,
                &dest.to_string_lossy(),
                None,
            )
            .unwrap();
            let rels: Vec<&str> = conflicts.iter().map(|c| c.relative_path.as_str()).collect();
            // Existing directory "docs" is NOT flagged as a conflict; only the 2 colliding files are.
            assert_eq!(rels.len(), 2, "expected 2 conflicts for {name}, got {rels:?}");
            assert!(rels.contains(&"alpha.txt"));
            assert!(rels.contains(&"docs/beta.txt"));

            // Apply mixed rules: Skip alpha.txt, KeepBoth docs/beta.txt; fresh.txt extracts normally.
            archive::extract_archive_with_conflicts(
                &archive_path,
                &dest.to_string_lossy(),
                false,
                vec![
                    ExtractConflictRule {
                        relative_path: "alpha.txt".to_owned(),
                        policy: ConflictPolicy::Skip,
                    },
                    ExtractConflictRule {
                        relative_path: "docs/beta.txt".to_owned(),
                        policy: ConflictPolicy::KeepBoth,
                    },
                ],
                ConflictPolicy::Overwrite,
                None,
            )
            .unwrap();

            assert_eq!(fs::read_to_string(dest.join("alpha.txt")).unwrap(), "OLD-ALPHA");
            assert_eq!(
                fs::read_to_string(dest.join("docs").join("beta.txt")).unwrap(),
                "OLD-BETA"
            );
            assert_eq!(
                fs::read_to_string(dest.join("docs").join("beta - Copy.txt")).unwrap(),
                "NEW-BETA"
            );
            assert_eq!(fs::read_to_string(dest.join("fresh.txt")).unwrap(), "NEW-FRESH");

            // Now extract with Overwrite on alpha.txt -> replaces existing content.
            archive::extract_archive_with_conflicts(
                &archive_path,
                &dest.to_string_lossy(),
                false,
                vec![ExtractConflictRule {
                    relative_path: "alpha.txt".to_owned(),
                    policy: ConflictPolicy::Overwrite,
                }],
                ConflictPolicy::Skip,
                None,
            )
            .unwrap();
            assert_eq!(fs::read_to_string(dest.join("alpha.txt")).unwrap(), "NEW-ALPHA");
        }

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn parallel_zip_extraction_preserves_all_entries_progress_and_conflicts() {
        let root = make_temp_dir("parallel_zip");
        let stage = root.join("stage");
        let sub_a = stage.join("dir_a");
        let sub_b = stage.join("dir_b").join("nested");
        fs::create_dir_all(&sub_a).unwrap();
        fs::create_dir_all(&sub_b).unwrap();

        let mut expected: Vec<(String, Vec<u8>)> = Vec::new();
        for i in 0..48usize {
            let (rel, dir) = if i % 3 == 0 {
                (format!("dir_a/file_{i:02}.dat"), &sub_a)
            } else if i % 3 == 1 {
                (format!("dir_b/nested/file_{i:02}.dat"), &sub_b)
            } else {
                (format!("root_{i:02}.dat"), &stage)
            };
            let len = if i % 7 == 0 { 96 * 1024 } else { 1024 + i * 37 };
            let data: Vec<u8> = (0..len).map(|b| ((b + i * 13) % 251) as u8).collect();
            let file_name = rel.rsplit('/').next().unwrap();
            fs::write(dir.join(file_name), &data).unwrap();
            expected.push((rel, data));
        }

        let mut sources = vec![
            sub_a.to_string_lossy().into_owned(),
            stage.join("dir_b").to_string_lossy().into_owned(),
        ];
        for i in 0..48usize {
            if i % 3 == 2 {
                sources.push(stage.join(format!("root_{i:02}.dat")).to_string_lossy().into_owned());
            }
        }

        let archive_path = archive::compress_entries(
            &sources,
            &root.to_string_lossy(),
            ArchiveFormat::Zip,
            Some("many"),
            None,
        )
        .unwrap();

        // 1. Background parallel job into fresh folder -> verify progress & exact bytes for all 48 files.
        let dest1 = root.join("out_parallel");
        fs::create_dir_all(&dest1).unwrap();
        let job_id = FileSystem::start_extract_job_with_conflicts(
            archive_path.clone(),
            dest1.to_string_lossy().into_owned(),
            false,
            Vec::new(),
            ConflictPolicy::Overwrite,
            None,
        )
        .unwrap();

        let mut final_snap = None;
        for _ in 0..400 {
            let snap = FileSystem::poll_archive_job(job_id).unwrap();
            if snap.state != TransferJobState::Running {
                final_snap = Some(snap);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        FileSystem::release_archive_job(job_id);

        let snap = final_snap.expect("parallel zip job should complete");
        assert_eq!(snap.state, TransferJobState::Done);
        assert_eq!(snap.total_items, 48);
        assert_eq!(snap.processed_items, 48);
        assert_eq!(snap.processed_bytes, snap.total_bytes);

        for (rel, data) in &expected {
            let actual = fs::read(dest1.join(rel)).unwrap();
            assert_eq!(&actual, data, "mismatch for {rel}");
        }

        // 2. Parallel extraction with mixed Skip + KeepBoth + Overwrite conflict rules.
        let dest2 = root.join("out_conflicts");
        fs::create_dir_all(dest2.join("dir_a")).unwrap();
        fs::write(dest2.join("dir_a").join("file_00.dat"), b"KEEP-EXISTING").unwrap();
        fs::write(dest2.join("root_02.dat"), b"KEEP-BOTH-OLD").unwrap();
        fs::write(dest2.join("root_05.dat"), b"WILL-OVERWRITE").unwrap();

        archive::extract_archive_with_conflicts(
            &archive_path,
            &dest2.to_string_lossy(),
            false,
            vec![
                ExtractConflictRule {
                    relative_path: "dir_a/file_00.dat".to_owned(),
                    policy: ConflictPolicy::Skip,
                },
                ExtractConflictRule {
                    relative_path: "root_02.dat".to_owned(),
                    policy: ConflictPolicy::KeepBoth,
                },
                ExtractConflictRule {
                    relative_path: "root_05.dat".to_owned(),
                    policy: ConflictPolicy::Overwrite,
                },
            ],
            ConflictPolicy::Overwrite,
            None,
        )
        .unwrap();

        assert_eq!(fs::read(dest2.join("dir_a").join("file_00.dat")).unwrap(), b"KEEP-EXISTING");
        assert_eq!(fs::read(dest2.join("root_02.dat")).unwrap(), b"KEEP-BOTH-OLD");
        let expected_02 = &expected.iter().find(|(r, _)| r == "root_02.dat").unwrap().1;
        assert_eq!(fs::read(dest2.join("root_02 - Copy.dat")).unwrap(), *expected_02);
        let expected_05 = &expected.iter().find(|(r, _)| r == "root_05.dat").unwrap().1;
        assert_eq!(fs::read(dest2.join("root_05.dat")).unwrap(), *expected_05);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn delete_job_parallel_removes_many_nested_readonly_files() {
        let root = make_temp_dir("delete_job_parallel");
        let target = root.join("node_modules_like");
        let mut expected_bytes = 0u64;
        let mut expected_dirs = 1u32; // target itself
        let mut expected_files = 0u32;

        for d in 0..12usize {
            let sub = target.join(format!("pkg_{d:02}")).join("lib");
            fs::create_dir_all(&sub).unwrap();
            expected_dirs += 2; // pkg_XX + lib
            for f in 0..15usize {
                let p = sub.join(format!("mod_{f:02}.js"));
                let content = vec![b'x'; 256 + (d * 15 + f)];
                expected_bytes += content.len() as u64;
                fs::write(&p, &content).unwrap();
                if f % 5 == 0 {
                    let mut perms = fs::metadata(&p).unwrap().permissions();
                    perms.set_readonly(true);
                    fs::set_permissions(&p, perms).unwrap();
                }
                expected_files += 1;
            }
        }

        let target_str = target.to_string_lossy().into_owned();
        let job_id = FileSystem::start_delete_job(vec![target_str.clone()]);

        let mut final_snap = None;
        for _ in 0..400 {
            let snap = FileSystem::poll_delete_job(job_id).unwrap();
            if snap.state != TransferJobState::Running {
                final_snap = Some(snap);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        FileSystem::release_delete_job(job_id);

        let snap = final_snap.expect("parallel delete job should finish");
        assert_eq!(snap.state, TransferJobState::Done);
        assert_eq!(snap.total_items, expected_dirs + expected_files);
        assert_eq!(snap.processed_items, expected_dirs + expected_files);
        assert_eq!(snap.total_bytes, expected_bytes as f64);
        assert_eq!(snap.deleted_bytes, expected_bytes as f64);
        assert_eq!(snap.removed_top_level, vec![target_str]);
        assert!(!target.exists());

        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn delete_job_removes_windows_long_path_tree() {
        let root = make_temp_dir("delete_job_longpath");
        let target = root.join("deep_root");
        // Build a nested path exceeding 280 chars using extended-length prefix for setup.
        let mut cur = target.clone();
        for i in 0..8 {
            cur = cur.join(format!("segment_{i}_aaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
        }
        assert!(cur.to_string_lossy().len() > 280);

        let setup_dir = std::path::PathBuf::from(format!(r"\\?\{}", cur.to_string_lossy()));
        fs::create_dir_all(&setup_dir).unwrap();
        let setup_file = setup_dir.join("leaf_file.txt");
        fs::write(&setup_file, b"deep-data").unwrap();

        let target_str = target.to_string_lossy().into_owned();
        let job_id = FileSystem::start_delete_job(vec![target_str.clone()]);

        let mut final_snap = None;
        for _ in 0..300 {
            let snap = FileSystem::poll_delete_job(job_id).unwrap();
            if snap.state != TransferJobState::Running {
                final_snap = Some(snap);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        FileSystem::release_delete_job(job_id);

        let snap = final_snap.expect("long-path delete job should finish");
        assert_eq!(snap.state, TransferJobState::Done, "error: {:?}", snap.error);
        assert_eq!(snap.total_items, 10); // deep_root + 8 segments + leaf_file.txt
        assert_eq!(snap.processed_items, 10);
        assert_eq!(snap.deleted_bytes, 9.0);
        assert!(!target.exists());

        fs::remove_dir_all(&root).unwrap();
    }

    /// Builds a minimal valid Stored ZIP file whose entry filename is raw GBK bytes with
    /// UTF-8 general-purpose flag bit 11 unset (matching legacy Windows ZIP tools).
    fn build_raw_gbk_zip(entry_name_gbk: &[u8], payload: &[u8]) -> Vec<u8> {
        let crc = crc32_ieee(payload);
        let name_len = entry_name_gbk.len() as u16;
        let size = payload.len() as u32;
        let mut out = Vec::new();

        // Local file header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags (bit 11 = 0, non-UTF-8)
        out.extend_from_slice(&0u16.to_le_bytes()); // method = Stored
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0x0021u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(entry_name_gbk);
        out.extend_from_slice(payload);

        let cd_offset = out.len() as u32;
        // Central directory header
        out.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version made by
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags (bit 11 = 0)
        out.extend_from_slice(&0u16.to_le_bytes()); // method = Stored
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0x0021u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(&0u16.to_le_bytes()); // comment len
        out.extend_from_slice(&0u16.to_le_bytes()); // disk start
        out.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        out.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        out.extend_from_slice(&0u32.to_le_bytes()); // local header offset
        out.extend_from_slice(entry_name_gbk);

        let cd_size = (out.len() as u32) - cd_offset;
        // End of central directory
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    fn crc32_ieee(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    #[test]
    fn gbk_encoded_zip_filenames_decode_cleanly_across_browse_conflicts_and_extract() {
        let root = make_temp_dir("gbk_zip");
        let zip_file = root.join("legacy_gbk.zip");
        let (gbk_bytes, _, had_err) = encoding_rs::GBK.encode("文档/中文说明.txt");
        assert!(!had_err);
        fs::write(&zip_file, build_raw_gbk_zip(&gbk_bytes, b"hello gbk")).unwrap();
        let zip_str = zip_file.to_string_lossy().into_owned();

        // 1. Virtual directory browsing decodes Chinese folder & filename cleanly
        let root_listing = archive::list_archive_dir(&zip_str, "", None).unwrap();
        assert_eq!(root_listing.entries.len(), 1);
        assert_eq!(root_listing.entries[0].name, "文档");
        assert!(root_listing.entries[0].is_dir);

        let sub_listing = archive::list_archive_dir(&zip_str, "文档", None).unwrap();
        assert_eq!(sub_listing.entries.len(), 1);
        assert_eq!(sub_listing.entries[0].name, "中文说明.txt");

        // 2. Conflict inspection uses decoded GBK path
        let dest = root.join("dest");
        fs::create_dir_all(dest.join("文档")).unwrap();
        fs::write(dest.join("文档").join("中文说明.txt"), "old").unwrap();
        let conflicts =
            archive::inspect_extract_conflicts(&zip_str, &dest.to_string_lossy(), None).unwrap();
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].relative_path, "文档/中文说明.txt");

        // 3. Selective extraction decodes GBK path
        let sel_out = root.join("sel");
        fs::create_dir_all(&sel_out).unwrap();
        archive::extract_archive_entries(
            &zip_str,
            &["文档/中文说明.txt".to_owned()],
            &sel_out.to_string_lossy(),
            None,
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(sel_out.join("中文说明.txt")).unwrap(),
            "hello gbk"
        );

        // 4. Full extraction preserves GBK Chinese folder & filename
        let full_out = root.join("full");
        fs::create_dir_all(&full_out).unwrap();
        let extracted_dir =
            archive::extract_archive(&zip_str, &full_out.to_string_lossy(), true, None).unwrap();
        assert_eq!(
            fs::read_to_string(Path::new(&extracted_dir).join("文档").join("中文说明.txt"))
                .unwrap(),
            "hello gbk"
        );

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn password_protected_zip_and_7z_require_validate_and_extract_with_password() {
        let root = make_temp_dir("encrypted_archives");
        let src_dir = root.join("secret");
        fs::create_dir_all(&src_dir).unwrap();
        fs::write(src_dir.join("note.txt"), "top secret payload").unwrap();

        let pw = "VeloFiles#2026";
        for (fmt, name) in [(ArchiveFormat::Zip, "enc_zip"), (ArchiveFormat::SevenZ, "enc_7z")] {
            let archive_path = archive::compress_entries(
                &[src_dir.to_string_lossy().into_owned()],
                &root.to_string_lossy(),
                fmt,
                Some(name),
                Some(pw),
            )
            .unwrap();

            let out_dir = root.join(format!("out_{name}"));
            fs::create_dir_all(&out_dir).unwrap();

            // Missing password -> structured ARCHIVE_PASSWORD_REQUIRED error
            let missing_err =
                archive::extract_archive(&archive_path, &out_dir.to_string_lossy(), true, None)
                    .unwrap_err();
            assert!(
                missing_err.starts_with("ARCHIVE_PASSWORD_REQUIRED:"),
                "expected password required for {name}, got: {missing_err}"
            );

            // Wrong password -> structured ARCHIVE_INVALID_PASSWORD error
            let wrong_err = archive::extract_archive(
                &archive_path,
                &out_dir.to_string_lossy(),
                true,
                Some("wrong-pass"),
            )
            .unwrap_err();
            assert!(
                wrong_err.starts_with("ARCHIVE_INVALID_PASSWORD:"),
                "expected invalid password for {name}, got: {wrong_err}"
            );

            // Correct password -> list, selective extract, and full extract all succeed
            let listing = archive::list_archive_dir(&archive_path, "secret", Some(pw)).unwrap();
            assert_eq!(listing.entries.len(), 1);
            assert_eq!(listing.entries[0].name, "note.txt");

            let sel_dir = root.join(format!("sel_{name}"));
            fs::create_dir_all(&sel_dir).unwrap();
            archive::extract_archive_entries(
                &archive_path,
                &["secret/note.txt".to_owned()],
                &sel_dir.to_string_lossy(),
                Some(pw),
            )
            .unwrap();
            assert_eq!(
                fs::read_to_string(sel_dir.join("note.txt")).unwrap(),
                "top secret payload"
            );

            let extracted = archive::extract_archive(
                &archive_path,
                &out_dir.to_string_lossy(),
                true,
                Some(pw),
            )
            .unwrap();
            assert_eq!(
                fs::read_to_string(Path::new(&extracted).join("secret").join("note.txt")).unwrap(),
                "top secret payload"
            );
        }

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn parallel_transfer_job_copies_many_loose_files_and_nested_folder_in_order_with_conflicts() {
        let root = make_temp_dir("parallel_transfer");
        let src_dir = root.join("src");
        let dst_dir = root.join("dst");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&dst_dir).unwrap();

        // 1. 40 loose files -> triggers top-level multi-threaded worker pool with mixed conflicts
        let mut plan = Vec::with_capacity(40);
        let mut expected_payloads: Vec<(String, Vec<u8>)> = Vec::with_capacity(40);
        for i in 0..40usize {
            let name = format!("item_{i:02}.dat");
            let data: Vec<u8> = (0..(1024 + i * 97)).map(|b| ((b + i * 7) % 251) as u8).collect();
            let p = src_dir.join(&name);
            fs::write(&p, &data).unwrap();
            let policy = match i {
                0 => ConflictPolicy::Skip,
                1 => ConflictPolicy::KeepBoth,
                2 => ConflictPolicy::Overwrite,
                _ => ConflictPolicy::Overwrite,
            };
            plan.push(TransferPlanItem {
                source: p.to_string_lossy().into_owned(),
                policy,
            });
            expected_payloads.push((name, data));
        }

        // Pre-seed collisions for items 0, 1, 2
        fs::write(dst_dir.join("item_00.dat"), b"KEEP-EXISTING-00").unwrap();
        fs::write(dst_dir.join("item_01.dat"), b"KEEP-BOTH-OLD-01").unwrap();
        fs::write(dst_dir.join("item_02.dat"), b"OVERWRITE-OLD-02").unwrap();

        let job_id = FileSystem::start_transfer_job(
            plan.clone(),
            dst_dir.to_string_lossy().into_owned(),
            TransferKind::Copy,
        )
        .unwrap();

        let mut final_snap = None;
        for _ in 0..400 {
            let snap = FileSystem::poll_transfer_job(job_id).unwrap();
            if snap.state != TransferJobState::Running {
                final_snap = Some(snap);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        FileSystem::release_transfer_job(job_id);

        let snap = final_snap.expect("parallel batch transfer should finish");
        assert_eq!(snap.state, TransferJobState::Done, "error: {:?}", snap.error);
        assert_eq!(snap.total_items, 40);
        assert_eq!(snap.processed_items, 40);
        assert_eq!(snap.skipped_count, 1);
        assert_eq!(snap.completed.len(), 39);
        assert_eq!(snap.overwritten_destinations.len(), 1);
        assert_eq!(snap.transferred_bytes, snap.total_bytes);

        // Verify deterministic input order in completed pairs
        for (pair, expected_plan) in snap.completed.iter().zip(plan.iter().skip(1)) {
            assert_eq!(pair.from, expected_plan.source);
        }

        // Verify exact file contents
        assert_eq!(fs::read(dst_dir.join("item_00.dat")).unwrap(), b"KEEP-EXISTING-00");
        assert_eq!(fs::read(dst_dir.join("item_01.dat")).unwrap(), b"KEEP-BOTH-OLD-01");
        assert_eq!(
            fs::read(dst_dir.join("item_01 - Copy.dat")).unwrap(),
            expected_payloads[1].1
        );
        assert_eq!(
            fs::read(dst_dir.join("item_02.dat")).unwrap(),
            expected_payloads[2].1
        );
        for (name, data) in expected_payloads.iter().skip(3) {
            assert_eq!(&fs::read(dst_dir.join(name)).unwrap(), data);
        }

        // 2. Single nested folder with 36 files -> triggers internal recursive parallel pool
        let tree_src = root.join("big_folder");
        let tree_dst_parent = root.join("tree_dst");
        fs::create_dir_all(&tree_dst_parent).unwrap();
        let mut tree_expected = Vec::new();
        for d in 0..6usize {
            let sub = tree_src.join(format!("sub_{d}"));
            fs::create_dir_all(&sub).unwrap();
            for f in 0..6usize {
                let rel = format!("sub_{d}/file_{f}.bin");
                let data = vec![((d * 17 + f * 31) % 251) as u8; 4096 + f * 512];
                fs::write(sub.join(format!("file_{f}.bin")), &data).unwrap();
                tree_expected.push((rel, data));
            }
        }

        let tree_job = FileSystem::start_transfer_job(
            vec![TransferPlanItem {
                source: tree_src.to_string_lossy().into_owned(),
                policy: ConflictPolicy::Overwrite,
            }],
            tree_dst_parent.to_string_lossy().into_owned(),
            TransferKind::Copy,
        )
        .unwrap();

        let mut tree_snap = None;
        for _ in 0..400 {
            let snap = FileSystem::poll_transfer_job(tree_job).unwrap();
            if snap.state != TransferJobState::Running {
                tree_snap = Some(snap);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        FileSystem::release_transfer_job(tree_job);

        let tree_snap = tree_snap.expect("parallel tree copy should finish");
        assert_eq!(tree_snap.state, TransferJobState::Done, "error: {:?}", tree_snap.error);
        assert_eq!(tree_snap.completed.len(), 1);
        for (rel, data) in &tree_expected {
            assert_eq!(
                &fs::read(tree_dst_parent.join("big_folder").join(rel)).unwrap(),
                data
            );
        }

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn quick_access_resolves_valid_existing_known_folders() {
        let items = ops::quick_access();
        assert!(!items.is_empty());
        assert_eq!(items[0].id, "home");
        assert!(Path::new(&items[0].path).is_dir());
        for item in &items[1..] {
            assert!(
                Path::new(&item.path).is_dir(),
                "quick_access item {} resolved to non-directory path {}",
                item.id,
                item.path
            );
        }
    }

    #[test]
    fn hardlink_dedupe_replaces_safely_verifies_toctou_and_enforces_boundaries() {
        let root = make_temp_dir("hardlink_dedupe");
        let dir_a = root.join("master_dir");
        let dir_b = root.join("dup_dir");
        let git_dir = root.join(".git");
        let cloud_dir = root.join("OneDriveMock");
        fs::create_dir_all(&dir_a).unwrap();
        fs::create_dir_all(&dir_b).unwrap();
        fs::create_dir_all(&git_dir).unwrap();
        fs::create_dir_all(&cloud_dir).unwrap();

        let payload = vec![0x5Au8; 64 * 1024];
        let expected_hash = blake3::hash(&payload).to_hex().to_string();

        let master = dir_a.join("video.bin");
        let dup_ok = dir_b.join("video_copy.bin");
        let dup_ro = dir_b.join("video_readonly.bin");
        let dup_tampered = dir_b.join("video_tampered.bin");
        let dup_git = git_dir.join("object.bin");
        let dup_cloud = cloud_dir.join("cloud_copy.bin");

        fs::write(&master, &payload).unwrap();
        fs::write(&dup_ok, &payload).unwrap();
        fs::write(&dup_ro, &payload).unwrap();
        let mut ro_perms = fs::metadata(&dup_ro).unwrap().permissions();
        ro_perms.set_readonly(true);
        fs::set_permissions(&dup_ro, ro_perms).unwrap();

        let mut tampered = payload.clone();
        tampered[1234] = 0xFF;
        fs::write(&dup_tampered, &tampered).unwrap();
        fs::write(&dup_git, &payload).unwrap();
        fs::write(&dup_cloud, &payload).unwrap();

        let tasks = vec![
            HardlinkTaskItem {
                master_path: master.to_string_lossy().into_owned(),
                target_path: dup_ok.to_string_lossy().into_owned(),
                expected_size: payload.len() as f64,
                expected_hash: expected_hash.clone(),
            },
            HardlinkTaskItem {
                master_path: master.to_string_lossy().into_owned(),
                target_path: dup_ro.to_string_lossy().into_owned(),
                expected_size: payload.len() as f64,
                expected_hash: expected_hash.clone(),
            },
            HardlinkTaskItem {
                master_path: master.to_string_lossy().into_owned(),
                target_path: dup_tampered.to_string_lossy().into_owned(),
                expected_size: payload.len() as f64,
                expected_hash: expected_hash.clone(),
            },
            HardlinkTaskItem {
                master_path: master.to_string_lossy().into_owned(),
                target_path: dup_git.to_string_lossy().into_owned(),
                expected_size: payload.len() as f64,
                expected_hash: expected_hash.clone(),
            },
            HardlinkTaskItem {
                master_path: master.to_string_lossy().into_owned(),
                target_path: dup_cloud.to_string_lossy().into_owned(),
                expected_size: payload.len() as f64,
                expected_hash: expected_hash.clone(),
            },
        ];

        let job_id = FileSystem::start_hardlink_dedupe_job(
            tasks,
            vec![cloud_dir.to_string_lossy().into_owned()],
        );
        let mut final_snap = None;
        for _ in 0..300 {
            let snap = FileSystem::poll_hardlink_dedupe_job(job_id).unwrap();
            if snap.state != TransferJobState::Running {
                final_snap = Some(snap);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        FileSystem::release_hardlink_dedupe_job(job_id);

        let snap = final_snap.expect("hardlink job should finish");
        assert_eq!(snap.state, TransferJobState::Done);
        assert_eq!(snap.linked_count, 2);
        assert_eq!(snap.reclaimed_bytes, (payload.len() * 2) as f64);
        assert_eq!(snap.failures.len(), 3);

        // Verify master, dup_ok, and dup_ro all share the exact same physical inode (link_count == 3)
        let id_master = hardlink::file_identity_for_test(&master).unwrap();
        let id_ok = hardlink::file_identity_for_test(&dup_ok).unwrap();
        let id_ro = hardlink::file_identity_for_test(&dup_ro).unwrap();
        assert_eq!(id_master.0, id_ok.0);
        assert_eq!(id_master.1, id_ok.1);
        assert_eq!(id_master.1, id_ro.1);
        assert_eq!(id_master.2, 3);
        assert_eq!(fs::read(&dup_ok).unwrap(), payload);

        // Verify tampered file was NOT modified or deleted
        assert_eq!(fs::read(&dup_tampered).unwrap(), tampered);

        // Verify zero leftover temp files in dup_dir
        for entry in fs::read_dir(&dir_b).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            assert!(!name.starts_with(".velofiles_hl_"), "leaked temp file: {name}");
        }

        // Re-running on an already-linked pair must be an idempotent no-op
        let job2 = FileSystem::start_hardlink_dedupe_job(
            vec![HardlinkTaskItem {
                master_path: master.to_string_lossy().into_owned(),
                target_path: dup_ok.to_string_lossy().into_owned(),
                expected_size: payload.len() as f64,
                expected_hash,
            }],
            vec![],
        );
        let mut snap2 = None;
        for _ in 0..200 {
            let s = FileSystem::poll_hardlink_dedupe_job(job2).unwrap();
            if s.state != TransferJobState::Running {
                snap2 = Some(s);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        FileSystem::release_hardlink_dedupe_job(job2);
        let snap2 = snap2.unwrap();
        assert_eq!(snap2.linked_count, 0);
        assert_eq!(snap2.skipped_already_linked, 1);
        assert_eq!(snap2.failures.len(), 0);

        fs::remove_dir_all(&root).unwrap();
    }
}
