//! OS Shell integration nshm crate (`os-shell`).
//!
//! Exports [`OsShell`] to TSX for Recycle Bin / Trash, mounted drives & capacity,
//! native Windows shell file icons, and launching files with default system apps.

mod cloud_wsl;
mod context_menu;
mod default_handler;
mod drag_out;
mod drives;
mod fonts;
mod icons;
mod logging;
mod open;
mod open_in_folder;
mod os_info;
mod packaged_verbs;
mod quick_access;
mod sort;
mod sta;
mod thumbnails;
mod trash;

use nsh_core::prelude::*;

pub use cloud_wsl::{CloudDriveItem, WslDistroItem};
pub use context_menu::ShellMenuResult;
pub use default_handler::ShellIntegrationStatus;
pub use drag_out::ExternalDragResult;
pub use drives::DriveInfo;
pub use icons::{SystemIconRequest, SystemIconResult};
pub use quick_access::PinnedFolder;
pub use trash::{TrashItem, TrashJobProgress};

/// Exports the `os-shell` native module to TSX.
#[native_module("os-shell")]
fn native(registry: &mut Registry) {
    logging::install_panic_hook();
    registry.module::<OsShell>();
}

/// Operating system shell integration helpers.
#[module]
pub struct OsShell;

#[module]
impl OsShell {
    /// Lists mounted drives / root volumes with capacity and free space.
    pub fn drives() -> Vec<DriveInfo> {
        drives::list_drives()
    }

    /// Asynchronously lists mounted drives / root volumes on a background worker thread
    /// so sleeping disks or slow network shares never stall the UI thread.
    pub async fn drives_async() -> Vec<DriveInfo> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(drives::list_drives)
                .await
                .unwrap_or_else(|_| drives::list_drives())
        }
        #[cfg(target_arch = "wasm32")]
        {
            drives::list_drives()
        }
    }

    /// Detects local cloud storage sync folders (OneDrive, iCloud, Dropbox, Google Drive, etc.).
    pub fn cloud_drives() -> Vec<CloudDriveItem> {
        cloud_wsl::list_cloud_drives()
    }

    /// Asynchronously detects local cloud storage sync folders off the UI thread.
    pub async fn cloud_drives_async() -> Vec<CloudDriveItem> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(cloud_wsl::list_cloud_drives)
                .await
                .unwrap_or_else(|_| cloud_wsl::list_cloud_drives())
        }
        #[cfg(target_arch = "wasm32")]
        {
            cloud_wsl::list_cloud_drives()
        }
    }

    /// Detects installed WSL distributions via the Windows Registry without waking stopped VMs.
    pub fn wsl_distros() -> Vec<WslDistroItem> {
        cloud_wsl::list_wsl_distros()
    }

    /// Asynchronously detects installed WSL distributions off the UI thread.
    pub async fn wsl_distros_async() -> Vec<WslDistroItem> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(cloud_wsl::list_wsl_distros)
                .await
                .unwrap_or_else(|_| cloud_wsl::list_wsl_distros())
        }
        #[cfg(target_arch = "wasm32")]
        {
            cloud_wsl::list_wsl_distros()
        }
    }

    /// Moves all files and folders in `paths` to the system Recycle Bin / Trash, returning the count moved.
    pub fn trash_entries(paths: Vec<String>) -> Result<u32, String> {
        trash::trash_entries(paths)
    }

    /// Asynchronously moves all files and folders in `paths` to the system Recycle Bin / Trash off the UI thread.
    pub async fn trash_entries_async(paths: Vec<String>) -> Result<u32, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || trash::trash_entries(paths))
                .await
                .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            trash::trash_entries(paths)
        }
    }

    /// Starts an asynchronous background Recycle Bin job with live progress, nuke guard, and cancellation.
    pub fn start_trash_job(paths: Vec<String>) -> u32 {
        trash::start_trash_job(paths)
    }

    /// Returns live or final progress for a Recycle Bin job (or `null` if released).
    pub fn poll_trash_job(job_id: u32) -> Option<TrashJobProgress> {
        trash::poll_trash_job(job_id)
    }

    /// Requests cancellation of an active background Recycle Bin job.
    pub fn cancel_trash_job(job_id: u32) {
        trash::cancel_trash_job(job_id);
    }

    /// Cancels if still running and releases memory held by a Recycle Bin job.
    pub fn release_trash_job(job_id: u32) {
        trash::release_trash_job(job_id);
    }

    /// Cancels and releases all active background Recycle Bin jobs.
    pub fn cancel_all_trash_jobs() {
        trash::cancel_all_trash_jobs();
    }

    /// Lists all items currently in the user's system Recycle Bin / Trash (newest first).
    pub async fn list_trash() -> Result<Vec<TrashItem>, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(trash::list_trash)
                .await
                .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            trash::list_trash()
        }
    }

    /// Restores the Recycle Bin / Trash items identified by `ids` back to their original locations.
    pub async fn restore_trash_items(ids: Vec<String>) -> Result<u32, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || trash::restore_trash_items(ids))
                .await
                .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            trash::restore_trash_items(ids)
        }
    }

    /// Permanently deletes the Recycle Bin / Trash items identified by `ids`.
    pub async fn delete_trash_items(ids: Vec<String>) -> Result<u32, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || trash::delete_trash_items(ids))
                .await
                .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            trash::delete_trash_items(ids)
        }
    }

    /// Empties the entire system Recycle Bin / Trash without confirmation UI.
    pub async fn empty_trash() -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(trash::empty_trash)
                .await
                .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            trash::empty_trash()
        }
    }

    /// Returns a `data:image/png;base64,...` URI for the OS native shell icon of a file or folder.
    ///
    /// On Windows this queries `SHGetFileInfoW` and caches icons per extension (or per path for `.exe`/`.ico`/`.lnk`).
    /// Returns `null` when unavailable.
    pub fn system_icon(path: String, is_dir: bool, extension: String) -> Option<String> {
        icons::extract_system_icon(&path, is_dir, &extension)
    }

    /// Asynchronously extracts a batch of OS native shell icons on a background blocking thread
    /// so virtualized file lists never stall the UI thread while scrolling cold folders.
    pub async fn system_icons_batch(requests: Vec<SystemIconRequest>) -> Vec<SystemIconResult> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || icons::extract_system_icons_batch(requests))
                .await
                .unwrap_or_default()
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = requests;
            Vec::new()
        }
    }

    /// Opens `path` with the operating system's default application.
    pub fn open_external(path: String) -> Result<(), String> {
        open::open_external(&path)
    }

    /// Opens the OS native "Open with…" application chooser dialog for `path`.
    pub fn open_with_dialog(path: String) -> Result<(), String> {
        open::open_with_dialog(&path)
    }

    /// Starts a native Windows OLE outbound drag-and-drop (`SHDoDragDrop`) for `paths` so files
    /// and folders can be dragged from VeloFiles into browsers, WeChat/QQ, Desktop, Photoshop, etc.
    pub async fn start_external_file_drag(paths: Vec<String>) -> ExternalDragResult {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || drag_out::start_external_file_drag(paths))
                .await
                .unwrap_or(ExternalDragResult {
                    effect: "none".to_owned(),
                    cancelled: true,
                })
        }
        #[cfg(target_arch = "wasm32")]
        {
            drag_out::start_external_file_drag(paths)
        }
    }

    /// Launches the system terminal rooted at `path` (or its parent folder if `path` is a file).
    pub fn open_in_terminal(path: String) -> Result<(), String> {
        open::open_in_terminal(&path)
    }

    /// Opens a file or folder in Visual Studio Code.
    pub fn open_in_vs_code(path: String) -> Result<(), String> {
        open::open_in_vscode(&path)
    }

    /// Resolves a `.lnk` shortcut or filesystem symlink to its target path, or `null` if not a link.
    pub fn resolve_shortcut_target(path: String) -> Option<String> {
        open::resolve_shortcut_target(&path)
    }

    /// Runs an executable or script with elevated administrator privileges.
    pub fn run_as_administrator(path: String) -> Result<(), String> {
        open::run_as_administrator(&path)
    }

    /// Sets the desktop wallpaper to the specified image file.
    pub fn set_desktop_wallpaper(path: String) -> Result<(), String> {
        open::set_desktop_wallpaper(&path)
    }

    /// Reveals and selects `path` in the OS native file manager (Windows File Explorer).
    pub fn reveal_in_file_explorer(path: String) -> Result<(), String> {
        open::reveal_in_file_explorer(&path)
    }

    /// Launches Windows File Explorer (`explorer.exe`) directly for a virtual shell namespace
    /// target (e.g. Control Panel `::{26EE0668-...}` or `shell:...`) without triggering
    /// `Folder\shell\open\command`.
    pub fn open_in_system_explorer(target: String) -> Result<(), String> {
        open::open_in_system_explorer(&target)
    }

    /// Opens the OS native Properties dialog (Windows File Explorer Properties sheet) for `path`.
    pub fn show_system_properties(path: String) -> Result<(), String> {
        open::show_system_properties(&path)
    }

    /// Opens the native OS folder picker dialog rooted at `initial_dir` (falling back to the
    /// nearest existing ancestor directory) and returns the selected folder path, or `null` when
    /// cancelled.
    pub async fn pick_folder(initial_dir: String, title: String) -> Result<Option<String>, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || open::pick_folder(&initial_dir, &title))
                .await
                .map_err(|e| format!("Folder picker worker failed: {e}"))?
        }
        #[cfg(target_arch = "wasm32")]
        {
            open::pick_folder(&initial_dir, &title)
        }
    }

    /// Asynchronously queries third-party Windows Shell context menu extensions (`IContextMenu` + Win11 `IExplorerCommand`)
    /// on a blocking worker + dedicated STA thread so the UI thread never stalls.
    pub async fn query_shell_menu(
        paths: Vec<String>,
        background: bool,
        extended: bool,
    ) -> Result<ShellMenuResult, String> {
        blocking(move || context_menu::query_shell_menu(paths, background, extended))
            .await
            .map_err(|e| format!("Shell menu query task failed: {e}"))?
    }

    /// Executes a shell context menu item from a live `query_shell_menu` session off the UI thread.
    pub async fn invoke_shell_menu_item(
        session_id: f64,
        item_id: u32,
        x: i32,
        y: i32,
    ) -> Result<String, String> {
        blocking(move || context_menu::invoke_shell_menu_item(session_id, item_id, x, y))
            .await
            .map_err(|e| format!("Shell menu invoke task failed: {e}"))?
    }

    /// Releases a live shell context menu session when the menu is dismissed.
    pub fn release_shell_menu(session_id: f64) {
        context_menu::release_shell_menu(session_id);
    }

    /// Releases all retained shell context menu COM sessions (called on app quit).
    pub fn release_all_shell_menus() {
        context_menu::release_all_shell_menus();
    }

    /// Shows the native Win32 classic context menu (`TrackPopupMenuEx`) at the current cursor position off the UI thread.
    pub async fn show_native_context_menu(
        paths: Vec<String>,
        background: bool,
        extended: bool,
    ) -> Result<String, String> {
        blocking(move || context_menu::show_native_context_menu(paths, background, extended))
            .await
            .map_err(|e| format!("Native context menu task failed: {e}"))?
    }

    /// Reads pinned filesystem folders from Windows File Explorer's Quick Access namespace.
    pub async fn windows_quick_access() -> Result<Vec<PinnedFolder>, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(quick_access::read_windows_quick_access)
                .await
                .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            quick_access::read_windows_quick_access()
        }
    }

    /// Returns the last-modified timestamp (ms) of Windows Quick Access's Jump List file
    /// for lightweight change detection, or `0` when unavailable.
    pub fn windows_quick_access_mtime() -> f64 {
        quick_access::quick_access_file_mtime_ms()
    }

    /// Returns 0-based sorted ranks for `names` using OS-native locale & natural numeric
    /// collation (matching Windows File Explorer's pinyin + logical number sort).
    pub fn name_sort_ranks(names: Vec<String>) -> Vec<u32> {
        sort::name_sort_ranks(&names)
    }

    /// Lists installed system font family names (deduplicated, sorted, excluding `@` vertical aliases).
    pub async fn system_fonts() -> Vec<String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(fonts::list_system_fonts)
                .await
                .unwrap_or_default()
        }
        #[cfg(target_arch = "wasm32")]
        {
            Vec::new()
        }
    }

    /// Queries whether VeloFiles is registered in HKCU as the default folder handler / Win+E handler.
    pub fn shell_integration_status() -> ShellIntegrationStatus {
        default_handler::status()
    }

    /// Returns command-line arguments passed on cold start (excluding argv[0]) for packaged builds.
    pub fn launch_args() -> Vec<String> {
        default_handler::launch_args()
    }

    /// Briefly registers an invisible Windows `IShellWindows` stand-in for `folder` so an external
    /// `SHOpenFolderAndSelectItems` ("Show in folder") caller delivers the target file paths.
    pub async fn capture_shell_selection(folder: String) -> Vec<String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || open_in_folder::capture_shell_selection(folder))
                .await
                .unwrap_or_default()
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = folder;
            Vec::new()
        }
    }

    /// Registers or unregisters VeloFiles in HKCU as the per-user default folder handler (zero UAC).
    pub fn set_default_folder_handler(enabled: bool) -> Result<bool, String> {
        default_handler::set_default_folder_handler(enabled)
    }

    /// Registers or unregisters VeloFiles in HKCU for Win+E and File Explorer icon launches (zero UAC).
    pub fn set_win_e_handler(enabled: bool) -> Result<bool, String> {
        default_handler::set_win_e_handler(enabled)
    }

    /// Returns a human-readable OS version label (e.g. `"Windows 11 24H2 (Build 26100)"`),
    /// distinguishing Windows 11 (`build >= 22000`) from Windows 10 kernel version `10.0`.
    pub fn os_version_label() -> Option<String> {
        os_info::os_version_label()
    }

    /// Appends one structured entry (`info`, `warn`, `error`, `debug`) to VeloFiles' rolling
    /// local log file (`%LocalAppData%\VeloFiles\logs\velofiles.log`).
    pub fn write_log(level: String, scope: String, message: String) {
        logging::write_log(&level, &scope, &message);
    }

    /// Ensures the per-user logs directory exists and returns its absolute path.
    pub fn log_dir_path() -> String {
        logging::ensure_log_dir_string()
    }

    /// Returns up to `max_lines` recent entries from `velofiles.log` (optionally WARN/ERROR only).
    pub fn recent_logs(max_lines: u32, errors_only: bool) -> String {
        logging::recent_logs(max_lines, errors_only)
    }

    /// Returns a `data:image/jpeg;base64,...` poster thumbnail rendered by the Windows Shell
    /// thumbnail provider for a file (videos, PDFs, Office documents, ...).
    ///
    /// Returns `null` when the shell has no thumbnail handler or extraction fails.
    pub async fn file_thumbnail(path: String, max_edge: u32) -> Option<String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            blocking(move || thumbnails::thumbnail_data_uri(&path, max_edge))
                .await
                .unwrap_or_default()
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (path, max_edge);
            None
        }
    }

    /// Releases transient per-file icon caches and asks the OS to trim the process working set
    /// when VeloFiles is sitting idle in the background/system tray.
    pub fn trim_memory() {
        icons::trim_icon_cache();
        thumbnails::trim_thumbnail_cache();
        #[cfg(windows)]
        {
            use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
            unsafe {
                let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_double_null_utf16_for_shell_op() {
        let buf = trash::format_double_null_utf16(&["C:\\a".to_owned(), "C:\\b".to_owned()]);
        assert_eq!(buf[buf.len() - 1], 0);
        assert_eq!(buf[buf.len() - 2], 0);
        assert_eq!(
            OsShell::trash_entries(vec!["Z:\\definitely_nonexistent_nsh_file".to_owned()]).unwrap(),
            0
        );
    }

    #[test]
    fn encodes_png_and_extracts_windows_folder_icon() {
        let uri = icons::encode_rgba_to_png_data_uri(2, 2, &[255u8; 16]);
        assert!(uri.starts_with("data:image/png;base64,iVBORw0KGgo"));
        #[cfg(windows)]
        {
            let icon = OsShell::system_icon("C:\\".to_owned(), true, String::new());
            assert!(
                icon.as_deref()
                    .unwrap_or("")
                    .starts_with("data:image/png;base64,iVBORw0KGgo")
            );
            let batch = icons::extract_system_icons_batch(vec![
                SystemIconRequest {
                    key: "__dir__".to_owned(),
                    path: String::new(),
                    is_dir: true,
                    extension: String::new(),
                },
                SystemIconRequest {
                    key: "ext:txt".to_owned(),
                    path: String::new(),
                    is_dir: false,
                    extension: "txt".to_owned(),
                },
                SystemIconRequest {
                    key: "ext:txt".to_owned(),
                    path: String::new(),
                    is_dir: false,
                    extension: "txt".to_owned(),
                },
            ]);
            assert_eq!(batch.len(), 3);
            assert!(batch[0].uri.as_deref().unwrap_or("").starts_with("data:image/png;base64,"));
            assert!(batch[1].uri.as_deref().unwrap_or("").starts_with("data:image/png;base64,"));
            assert_eq!(batch[1].uri, batch[2].uri);

            // Custom-icon folders (`dir:*`) query the real directory path via SHGetFileInfoW.
            if let Ok(profile) = std::env::var("USERPROFILE") {
                let pictures = format!(r"{profile}\Pictures");
                if std::path::Path::new(&pictures).is_dir() {
                    let custom = icons::extract_system_icons_batch(vec![
                        SystemIconRequest {
                            key: format!("sm:dir:{}", pictures.to_ascii_lowercase()),
                            path: pictures.clone(),
                            is_dir: true,
                            extension: String::new(),
                        },
                        SystemIconRequest {
                            key: format!("md:dir:{}", pictures.to_ascii_lowercase()),
                            path: pictures.clone(),
                            is_dir: true,
                            extension: String::new(),
                        },
                        SystemIconRequest {
                            key: format!("lg:dir:{}", pictures.to_ascii_lowercase()),
                            path: pictures.clone(),
                            is_dir: true,
                            extension: String::new(),
                        },
                        SystemIconRequest {
                            key: format!("xl:dir:{}", pictures.to_ascii_lowercase()),
                            path: pictures,
                            is_dir: true,
                            extension: String::new(),
                        },
                    ]);
                    assert_eq!(custom.len(), 4);
                    for item in &custom {
                        assert!(
                            item.uri
                                .as_deref()
                                .unwrap_or("")
                                .starts_with("data:image/png;base64,iVBORw0KGgo")
                        );
                    }
                    // Small (SHIL_SMALL) and Jumbo (SHIL_JUMBO) must produce distinct images.
                    assert_ne!(custom[0].uri, custom[3].uri);
                }
            }

            // Verify top-left legacy icon detector catches 32x32 tucked in 256x256 canvas
            // while accepting genuine 256x256 icons.
            let mut legacy = vec![0u8; 256 * 256 * 4];
            for y in 0..32usize {
                for x in 0..32usize {
                    legacy[(y * 256 + x) * 4 + 3] = 255;
                }
            }
            assert!(icons::is_top_left_tucked_legacy_icon(256, 256, &legacy));

            let mut full = vec![0u8; 256 * 256 * 4];
            full[(200 * 256 + 200) * 4 + 3] = 255;
            assert!(!icons::is_top_left_tucked_legacy_icon(256, 256, &full));
        }
    }

    #[cfg(windows)]
    #[test]
    fn lists_system_installed_fonts() {
        let fonts = fonts::list_system_fonts();
        assert!(!fonts.is_empty(), "expected Windows to report installed system fonts");
        assert!(
            fonts.iter().all(|f| !f.starts_with('@') && !f.is_empty()),
            "vertical @-prefixed font aliases must be filtered out"
        );
        assert!(
            fonts.iter().any(|f| f.eq_ignore_ascii_case("Segoe UI")
                || f.eq_ignore_ascii_case("Arial")
                || f.eq_ignore_ascii_case("Consolas")),
            "expected standard Windows font in list, got sample: {:?}",
            &fonts[..fonts.len().min(10)]
        );
    }

    #[test]
    fn sorts_filenames_with_windows_logical_and_locale_collation() {
        let names = vec![
            "file10.txt".to_owned(),
            "file2.txt".to_owned(),
            "gamma.lnk".to_owned(),
            "Alpha.lnk".to_owned(),
            "beta.lnk".to_owned(),
            "Visual Studio Code.lnk".to_owned(),
            "Visual Studio 2022.lnk".to_owned(),
        ];
        let ranks = OsShell::name_sort_ranks(names.clone());
        assert_eq!(ranks.len(), names.len());
        // Natural numeric ordering: file2 < file10, Visual Studio 2022 < Visual Studio Code
        assert!(ranks[1] < ranks[0], "file2 should sort before file10: {ranks:?}");
        assert!(
            ranks[6] < ranks[5],
            "Visual Studio 2022 should sort before Visual Studio Code: {ranks:?}"
        );
        // Locale-aware case-insensitive collation: Alpha < beta < gamma
        let mut ordered: Vec<(u32, &str)> = ranks
            .iter()
            .zip(names.iter())
            .map(|(&r, n)| (r, n.as_str()))
            .collect();
        ordered.sort_by_key(|&(r, _)| r);
        let alpha = ranks[3];
        let beta = ranks[4];
        let gamma = ranks[2];
        assert!(
            alpha < beta && beta < gamma,
            "expected Alpha.lnk < beta.lnk < gamma.lnk, got ordered={ordered:?}"
        );
    }

    #[test]
    fn parses_quick_access_tsv_and_deduplicates() {
        let raw = "3mf\tD:\\Work\\3mf\r\n3mf\tD:\\Work\\3mf\\\r\nUI\tF:\\Design\\UI\r\n";
        let items = quick_access::parse_quick_access_output(raw);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].label, "3mf");
        assert_eq!(items[0].path, r"D:\Work\3mf");
        assert_eq!(items[1].label, "UI");
    }

    #[test]
    fn parses_recycle_bin_i_metadata_v1_and_v2() {
        // Version 2 header (Windows 10/11)
        let path_w: Vec<u16> = r"F:\Temp\hello.txt".encode_utf16().chain([0]).collect();
        let mut v2 = Vec::new();
        v2.extend_from_slice(&2u64.to_le_bytes());
        v2.extend_from_slice(&1234u64.to_le_bytes());
        v2.extend_from_slice(&133_500_000_000_000_000u64.to_le_bytes());
        v2.extend_from_slice(&(path_w.len() as u32).to_le_bytes());
        for u in &path_w {
            v2.extend_from_slice(&u.to_le_bytes());
        }
        let (p2, s2, t2) = trash::parse_windows_recycle_i_file(&v2).unwrap();
        assert_eq!(p2, r"F:\Temp\hello.txt");
        assert_eq!(s2, 1234);
        assert!(t2 > 1_700_000_000_000.0);

        // Version 1 header (520-byte fixed buffer)
        let mut v1 = Vec::new();
        v1.extend_from_slice(&1u64.to_le_bytes());
        v1.extend_from_slice(&42u64.to_le_bytes());
        v1.extend_from_slice(&133_500_000_000_000_000u64.to_le_bytes());
        for u in &path_w {
            v1.extend_from_slice(&u.to_le_bytes());
        }
        v1.resize(24 + 520, 0);
        let (p1, s1, _) = trash::parse_windows_recycle_i_file(&v1).unwrap();
        assert_eq!(p1, r"F:\Temp\hello.txt");
        assert_eq!(s1, 42);
    }

    #[test]
    fn trashes_lists_and_restores_temp_file_round_trip() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("velofiles_trash_rt_{stamp}"));
        std::fs::create_dir_all(&dir).unwrap();
        let probe_name = format!("probe_{stamp}.txt");
        let file = dir.join(&probe_name);
        std::fs::write(&file, "recycle-payload").unwrap();
        // Resolve Windows 8.3 short temp paths (e.g. RUNNER~1 on CI) to canonical long paths
        // so `$I*` Recycle Bin metadata paths match reliably.
        let canonical = std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone());
        let canonical_str = canonical.to_string_lossy().into_owned();
        let file_str = canonical_str
            .strip_prefix(r"\\?\")
            .unwrap_or(&canonical_str)
            .to_owned();

        let trashed_count = OsShell::trash_entries(vec![file_str.clone()]).unwrap();
        assert_eq!(trashed_count, 1);
        assert!(!file.exists());

        let list = trash::list_trash().unwrap();
        let found = list
            .into_iter()
            .find(|it| {
                it.original_path.eq_ignore_ascii_case(&file_str)
                    || it.name.eq_ignore_ascii_case(&probe_name)
            })
            .expect("trashed temp file should appear in list_trash()");
        assert_eq!(found.name, probe_name);

        let restored = trash::restore_trash_items(vec![found.id.clone()]).unwrap();
        assert_eq!(restored, 1);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "recycle-payload");

        let list_after = trash::list_trash().unwrap();
        assert!(!list_after.iter().any(|it| it.id == found.id));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_volume_guid_and_detects_size_limit_exceeded() {
        assert_eq!(
            trash::extract_volume_guid(r"\\?\Volume{91927d2d-12d8-467b-bb30-0fc11a22032a}\"),
            Some("{91927d2d-12d8-467b-bb30-0fc11a22032a}".to_owned())
        );
        assert_eq!(trash::extract_volume_guid(r"D:\"), None);

        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("velofiles_size_limit_{stamp}"));
        let sub = dir.join("nested");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.join("a.bin"), vec![0u8; 600]).unwrap();
        std::fs::write(sub.join("b.bin"), vec![0u8; 600]).unwrap();

        assert!(!trash::exceeds_size_limit(std::slice::from_ref(&dir), 1200));
        assert!(trash::exceeds_size_limit(std::slice::from_ref(&dir), 1199));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn trash_job_recycles_and_reports_done_progress() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("velofiles_trash_job_{stamp}"));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(format!("job_probe_{stamp}.txt"));
        std::fs::write(&file, "trash-job-payload").unwrap();
        let file_str = file.to_string_lossy().into_owned();

        let job_id = OsShell::start_trash_job(vec![file_str.clone()]);
        let mut final_snap = None;
        for _ in 0..300 {
            let snap = OsShell::poll_trash_job(job_id).unwrap();
            if snap.state != "running" {
                final_snap = Some(snap);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        OsShell::release_trash_job(job_id);

        let snap = final_snap.expect("trash job should finish");
        assert_eq!(snap.state, "done", "error: {:?}", snap.error);
        assert_eq!(snap.total_items, 1);
        assert!(!file.exists());

        // Clean up the recycled probe from Recycle Bin
        if let Ok(list) = trash::list_trash()
            && let Some(found) = list
                .into_iter()
                .find(|it| it.original_path.eq_ignore_ascii_case(&file_str))
        {
            let _ = trash::delete_trash_items(vec![found.id]);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn formats_virtual_shell_namespace_args_for_system_explorer() {
        assert_eq!(
            open::format_explorer_shell_arg("::{26EE0668-A00A-44D7-9371-BEB064C98683}"),
            "shell:::{26EE0668-A00A-44D7-9371-BEB064C98683}"
        );
        assert_eq!(
            open::format_explorer_shell_arg(
                r#"  "::{26EE0668-A00A-44D7-9371-BEB064C98683}\8\::{7B81BE6A-CE2B-4676-A29E-EB907A5126C5}"  "#
            ),
            r"shell:::{26EE0668-A00A-44D7-9371-BEB064C98683}\8\::{7B81BE6A-CE2B-4676-A29E-EB907A5126C5}"
        );
        assert_eq!(
            open::format_explorer_shell_arg("shell:::{26EE0668-A00A-44D7-9371-BEB064C98683}"),
            "shell:::{26EE0668-A00A-44D7-9371-BEB064C98683}"
        );
        assert_eq!(
            open::format_explorer_shell_arg("shell:ControlPanelFolder"),
            "shell:ControlPanelFolder"
        );
        assert_eq!(
            open::format_explorer_shell_arg(
                r"C:\Users\me\Desktop\GodMode.{ED7BA470-8E54-465E-825C-99712043E01C}"
            ),
            r"C:\Users\me\Desktop\GodMode.{ED7BA470-8E54-465E-825C-99712043E01C}"
        );
    }
}
