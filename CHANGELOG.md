# Changelog

All notable changes to **VeloFiles** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **Video Poster Thumbnails in Grid & Details Views**: Grid view and the Details pane now show the same poster frame Windows Explorer does for video files (and for any other format an installed codec or thumbnail pack provides), extracted through the shell thumbnail provider with a bounded in-memory cache; files without a provider keep their file icon.

## [0.4.3] - 2026-12-13

### Added
- **DiskTree Duplicate Finder & Safe NTFS Hardlink Deduplication**: Added a 4-stage funnel duplicate scanner built on DiskTree's CSR Arena with OS inode hardlink collapsing, partial/full BLAKE3 hashing, smart keep policies, Last-Copy Guard, crash-safe 4-step NTFS hardlink merging (dual-side TOCTOU verification plus cloud/system/VCS/ADS guards), and lightweight live external-change detection with a Rescan banner.
- **DiskTree Smart Space Health Analyzer**: Added instantaneous in-memory cleanup suggestions for regenerable developer build caches (`target`, `node_modules`, `.next`, `.vite`, `__pycache__`, etc.), old installers & disk images, already-extracted archives, and large crash dumps/stale logs, paired with a tri-state safe-selection checkbox and one-click Treemap drill-in.
- **Column-Major List View (#10)**: Added a Windows File Explorer-style column-major **List** view alongside Details, Grid, and Columns views.
- **SVG Image Rendering Across Previews & Thumbnails**: Added native SVG rendering in Quick Look, the Details pane, and Grid view thumbnails.
- **Mouse Side-Button Navigation & `Ctrl + Wheel` View Cycling**: Added mouse Back/Forward side-button directory navigation and `Ctrl + Wheel` cycling across icon sizes and view modes.

### Changed
- **Parallel Win32 Folder-Size Scanning & Sibling Cache Preservation**: Parallelized Win32 folder-size traversal and preserved unaffected sibling directory caches across file mutations.
- **Native Special Folder Icons, Hidden Item Dimming & Compact Update Indicator**: Rendered native Windows special folder icons, synced shortcut icon styles, dimmed hidden files and folders, and simplified the sidebar update indicator to an icon-only button.
- **Dynamic DiskTree Worker Presets & Scan-Time Control Guards**: Dynamically adapted DiskTree scan worker presets to the host CPU core count without duplicate tiers, and disabled conflicting toolbar/threshold controls while scans or dedupe jobs run.

### Fixed
- **1:1 DPI-Sharp Multi-Tier Windows Shell Icons**: Extracted multi-tier Windows Shell icons for crisp 1:1 DPI rendering across all icon sizes.
- **Relocated Windows User Folders via Known Folder API**: Resolved moved user folders (Desktop, Documents, Downloads, etc.) via the Windows Known Folder API with live refresh.
- **Flicker-Free Quick Look File Stepping**: Eliminated dialog fade flicker and toolbar layout shift when stepping between adjacent files in Quick Look.
- **Same-Folder Folder-Size Scan Stability**: Prevented same-folder updates from prematurely aborting in-progress folder-size scans.

## [0.4.2] - 2026-12-12

### Added
- **Customizable Keyboard Shortcuts**: Redesigned **Settings → Shortcuts** into an interactive keybinding editor grouped by **Navigation & Tabs**, **File Operations**, and **Views & Tools** with live key recording, platform-reserved key validation, inline conflict detection & replacement, per-action clear/reset, one-click reset-all, instant hot rebinding, and synced shortcut hints across toolbars, menus, and tray items.
- **Dedicated File Preview Settings**: Added **Settings → File Preview** to configure Spacebar Quick Look, default video/audio playback behavior (auto-play, mute, loop), code soft-wrap, Markdown rendered/source mode (plus live header toggle inside Quick Look), max inline text preview size, and Details pane inline text / 3D previews.
- **Global Columns View & Per-Folder View Toggle (#2)**: Columns view now applies globally across all hierarchical folders without clobbering saved per-folder Details/Grid layouts, preserves Columns view inside empty subfolders, and adds a **Remember view per folder** toggle under **Settings → Files & folders**.
- **Tab Bar Quick Gestures & Pinned Tab Ordering (#1)**: Added double-click and middle-click tab closing, mouse-wheel tab switching, automatic window close when closing the last unpinned tab, left-grouped pinned tab ordering, and streamlined tab context menus.

### Changed
- **Streamlined `.3mf` Interaction & Details Pane Layout**: Double-clicking `.3mf` files now opens them in the system default application (e.g. slicer) while pressing `Space` opens Quick Look and **Browse contents** enters the virtual archive view; fixed Details pane action button overflow.

### Fixed
- **RTL Arabic/Persian Cursive Shaping & Tab Path Tooltips (#3)**: Removed legacy zero-width Word Joiner injection that broke Arabic/Persian cursive ligatures, locked LTR base direction on single-line labels so RTL filenames keep proper layout and trailing extensions, calibrated Arabic/Persian width estimation, and added full-path hover tooltips to truncated tabs.
- **Tab-Switch Scroll & View State Preservation**: Preserved file list/grid scroll offsets, active Settings section/search/scroll position, Trash filter/sort state, and collapsed folder groups when switching between tabs.
- **Click Flicker & List Viewport Jump Prevention**: Stabilized `resource()` source keys and skipped no-op pane updates to eliminate redundant disk reloads and empty-folder flicker on click, and consumed `selectionScrollSeq` once so clicking list items never causes repeated viewport jumps.
- **Windows Shell Virtual Namespaces & Stale Favorites/Tags**: Forwarded Control Panel and virtual Windows shell namespaces back to Windows Explorer when registered as default handler; added one-click **Unpin from Favorites** on missing favorite folders and pruned deleted local paths from colored tags.
- **Auto-Updater Startup Retries & Clean Quit**: Retried failed startup update checks cleanly and aborted in-progress update downloads automatically when quitting from the system tray.

## [0.4.1] - 2026-12-11

### Added
- **CommandBar "Extract All" & Custom Destination Dialog**: Selecting any supported archive (`.zip`, `.7z`, `.rar`, `.tar.*`, `.gz`, `.3mf`) shows a contextual **Extract all** button in the CommandBar (alongside **Extract to…** in the context menu) that opens a Windows-style **Extract Compressed Folder** dialog with pre-filled destination path, native Windows folder picker (`Browse…`), automatic creation of new destination directories, and a **Show extracted files when complete** toggle.
- **Collapsible Group Headers in Details & Grid Views**: Added Windows File Explorer-style expand/collapse chevrons to group headers with click-to-toggle, right-click actions (**Collapse/Expand group**, **Collapse all groups**, **Expand all groups**), per-folder session memory, temporary auto-expand during search filtering, and auto-expand when revealing a file inside a collapsed group.
- **Windows Explorer-Style Downloads Defaults**: Uncustomized **Downloads** folders now default to **Group by Date modified** and **Sort by Date modified (descending)** while preserving any manual layout overrides.

### Changed
- **Explorer-Aligned Sort & Group Bucket Ordering**: Aligned folder/file positioning with Windows File Explorer (`IShellFolder::CompareIDs`, folders first when ascending and last when descending), reversed group bucket order when toggling ascending/descending direction, and defaulted first-click sorting on **Date modified** and **Size** columns to descending.
- **Reliable Automated Release Pipeline**: Adopted cached `native-shell/setup-nsh@v1` pinned to NSH `0.9.0` and fixed PowerShell `-PreviousArchives` argument binding in `scripts/package-windows.ps1` for delta patch packaging.

## [0.4.0] - 2026-12-11

### Added
- **Native Windows OLE Outbound File Drag-and-Drop**: Drag local files and folders out of VeloFiles directly into browsers, chat apps, Desktop, or other native Windows applications via `SHDoDragDrop` with self-drop protection.
- **Enhanced Tab Management & Drag Interactions**: Overflowing top tabs shrink and scroll smoothly with a pinned `+` button; tab context menus add Close Others / Close to Left / Close to Right / Close All (preserving pinned tabs); drag tabs across windows to merge, drag horizontally to reorder, or dwell 400ms (or hold `Shift`) over another tab to split into Dual Pane.
- **Encrypted Archives & Legacy GBK ZIP Support**: Browse and extract password-protected `.zip`, `.7z`, and `.rar` archives with password prompts, plus automatic GBK/GB18030 filename fallback for legacy Windows ZIP files.
- **Windows 11-Style WSL Linux Integration**: Collapsible top-level `Linux` Sidebar tree node with Tux icon, lazy distribution & subfolder expansion, `linux://` overview view, and `Linux > Distro > …` breadcrumb navigation.
- **File Shelf Drag-and-Drop Cues**: Displays a blue dashed drop bar above the Status Bar when dragging files while Shelf is collapsed, along with active highlights and an inline drop pill when Shelf is open.
- **Cancelable Update Downloads & Delta Patch Releases**: Auto-updater supports `AbortSignal` download cancellation and publishes binary `.patch` delta updates against recent releases.

### Changed
- **Large Folder Virtualization & Parallel Bulk Transfers**: Adopted NSH 0.9.0 `ReadonlyListSource` for large folders and parallelized cross-volume copy/move transfers.
- **Streaming `.tar.xz` & Faster `.7z` Extraction**: Switched `.tar.xz` extraction to streaming I/O without loading full archives into memory and improved `.7z` decoding throughput.
- **Unified Desktop Typography & Layout Alignment**: Standardized desktop font sizing across Sidebar, Settings, Address Bar, and compact controls, aligned the full-bleed Sidebar settings footer with the Status Bar, and eliminated CJK vertical clipping.
- **Modular Core Refactoring**: Split `actionsTransfer`, `App`, and `Sidebar` into focused, maintainable modules.

### Fixed
- **Exact File Selection for "Show in Folder" (`SHOpenFolderAndSelectItems`)**: Added an `IShellWindows` COM proxy and cold-start `/select` argument handling so revealing a file from external apps opens its folder, scrolls to it, and selects it directly.
- **Launch-at-Login Switch Jump**: Cached Windows login-startup state so re-entering Settings no longer causes the startup toggle to animate unexpectedly.
- **Release Notes Locale Sync**: Synced the What's New dialog immediately when switching UI languages and included localized Chinese release notes in update manifests.

## [0.3.0] - 2026-12-10

### Added
- **Marquee Drag-Selection in Details & Grid Views**: Click and drag across empty space in Details or Grid view to lasso-select multiple files with live visual highlight, `Ctrl` toggle and `Shift` additive modes, edge auto-scroll, and zero conflict with file drag-and-drop.
- **Floating Toast Notification Stack & Localized Errors**: Upgraded cramped status bar notices into a floating multi-toast stack with hover-pause, one-click error copying, Windows illegal filename validation, and localized native error messages.
- **Rolling Local Logging & UI Error Boundary**: Added a 2 MiB rolling local log file under `%LocalAppData%\VeloFiles\logs` with Rust panic hooks, an "Open logs folder" shortcut in Settings → About, and resilient `AppErrorBoundary` recovery cards.
- **Extract-Here Conflict Confirmation**: Extracting an archive directly into the current folder now inspects collisions across `.zip`, `.7z`, `.tar.*`, `.gz`, and `.rar` first and prompts with `Skip` / `Keep both` / `Overwrite` / `Apply to all` before writing.
- **System Tray Update Badge & Actions**: Shows a badged tray icon, dynamic version/progress tooltip, and one-click "Update Available…" / "Restart to Install" tray menu actions when updates are detected or ready.
- **Address Bar Breadcrumb Overflow & Sidebar Navigation Polish**: Caps overly long breadcrumb folder names with end ellipsis and full-name tooltips, collapses overflowing ancestor segments into a `···` dropdown menu, opens Home when clicking the "This PC" header (folding via chevron), and shows target subfolder names in extract context menu labels.

### Changed
- **Faster Archive Extraction (`zlib-rs` SIMD + Multi-Threaded ZIP)**: Switched `flate2` to the `zlib-rs` SIMD backend, added directory creation caching and raw metadata scanning, and implemented multi-threaded work-stealing parallel ZIP extraction.
- **Faster Permanent Delete & Instant Recycle Bin Preflight**: Upgraded permanent deletion to a single-pass multi-threaded leaf-file remover with Windows `\\?\` long-path support, and optimized Recycle Bin preflight with `FindNextFileW` metadata reuse plus a 120ms scan budget backed by `RecycleGuardSink`.
- **Streamlined Delete & System Tray Settings**: Moving items to the Recycle Bin now executes immediately without a confirmation dialog (while `Shift+Delete` and Recycle Bin overflow still confirm), and the system tray icon now follows background-resident mode directly.
- **Upgraded to NSH 0.9.0**: Upgraded all native extensions to `nsh-core 0.9.0` and icon modules to `0.2.4` for lower hidden-window memory usage, faster list/layout rendering, and embedded Windows executable version metadata.

### Fixed
- **Folder Size Calculation Infinite Loop**: Eliminated a reactive read-write ping-pong loop in `folderSizes.ts` when auto-calculating folder sizes during directory navigation.
- **Global Hotkey & Native Error Localization**: Localized global hotkey conflict error messages and native filesystem error feedback cleanly across English and Simplified Chinese.
- **Marquee Blank-Press Timing**: Cleared post-marquee blank-click suppression immediately on the next pointer down so rapid follow-up clicks to deselect always register.

## [0.2.0] - 2026-12-08

### Added
- **TortoiseGit-Style Git Status Overlays (`ext/git`)**: standalone Git native module showing bottom-left Fluent status badges, ancestor folder bubbling, multi-repo parent scanning, status bar branch/ahead-behind pill, debounced live repository watching with `.gitignore` filtering, and dedicated Git Settings.
- **File Shelf, Transfer Pause/Resume & Tab Drag-to-Detach**: cross-folder **File Shelf** staging dock (`Alt+Shift+S`), pause/resume support for active copy/move transfers, and dragging any tab outside the window to detach it into a new VeloFiles window.
- **Cloud Drives & WSL Discovery**: automatic Sidebar detection for OneDrive, iCloud, Dropbox, Google Drive, Nutstore, and other cloud providers plus registry-based WSL distribution browsing (`\\wsl.localhost\...`) without booting stopped VMs.
- **Enhanced Sidebar & Tab Bar Drag-and-Drop**: drag folders directly onto Sidebar **Favorites** to pin, drag files/folders onto colored **Tags** (with 320ms spring-load tab switching), drag folders onto the **Top Tab Bar** to open new tabs, and drag Sidebar shortcuts out onto tabs, folders, panes, Shelf, or Tags.
- **Non-Blocking Delete/Recycle Bin Progress & Nuke Guard**: live progress banner with cancellation for permanent delete and Recycle Bin jobs, plus automatic confirmation before permanently deleting items that exceed Recycle Bin limits.
- **Sidebar Update Controls & Release Notes Modal**: unobtrusive Sidebar footer update actions, optional auto-download with live progress spinner, and a built-in What's New dialog.

### Fixed
- **Directory/Git Watcher & Shutdown Hang Prevention**: fixed Win32 `WaitForMultipleObjects` stop-event starvation under write floods, offloaded directory & Git watcher open/stop joins off the UI thread, balanced COM `CoInitializeEx`/`CoUninitialize` in icon extraction (skipping disk icon queries on UNC/WSL paths), added overlapped Named Pipe timeouts for `VeloFilesIndexService`, and released retained shell menu COM sessions on app quit.
- **Drag Measurement & Slow Directory Feedback**: eliminated per-mouse-move `.measure()` IPC storms during drags, added measurement timeout guards, and added non-flickering slow directory switching indicators in `FileListView`.
- **Drive Capacities & Multi-Window Reliability**: live-refresh drive free space truncated to match Windows Explorer, localized default disk labels, and hardened transfer/delete/updater/multi-window edge cases.

## [0.1.0] - 2026-12-08

### Added
- **Arke-inspired Tabbed Windows Explorer Shell**: custom integrated TitleBar tabs with pinning, duplication, `Ctrl+Shift+T` reopen, tab drag-to-detach into new windows, optional startup session restore, Home overview, and independent multi-window support (`Ctrl+N`, Single Window toggle, system tray minimize & single-window relaunch).
- **Dual Pane, File Shelf & Rich View Modes**: side-by-side Dual Pane (`Alt+Shift+P`, tab drag-to-split & detach, Swap/Sync), cross-folder **File Shelf** staging dock (`Alt+Shift+S`), Details / Grid / Miller Columns views, icon size presets, compact density, `Group by` per-folder persistence, live Address Bar path autocomplete (`Ctrl+L`), and in-app Recycle Bin (`trash://`).
- **TortoiseGit-Style Git Status Overlays (`ext/git`)**: standalone Git native module showing bottom-left Fluent status badges, ancestor folder bubbling, multi-repo parent scanning, status bar branch/ahead-behind pill, debounced live repository watching with `.gitignore` filtering, and dedicated Git Settings.
- **Cloud Drives & Registry-Based WSL Discovery**: automatic Sidebar detection for OneDrive, Dropbox, Google Drive, iCloud, Nutstore, and other cloud providers plus zero-VM-boot WSL distribution browsing (`\\wsl.localhost\...`).
- **Spacebar Quick Look & 3D Preview**: native video/audio players, syntax-highlighted code & Markdown, CSV/TSV tables, WinRT PDF preview, and interactive WebGL2 3D model viewer (`.stl`, `.obj`, `.glb`, `.gltf`) with dark-mode-aware initial viewport background.
- **Multi-Format Archives & Virtual Browsing**: browse `.zip`, `.7z`, `.3mf`, `.tar.*`, and `.rar` as read-only virtual folders (`archive://`) with Quick Look, selective extraction, dedicated `.3mf` package banner, and asynchronous background compress/extract with progress & cancellation.
- **Disk Space Analyzer (DiskTree)**: opt-in multi-threaded Rust scanner (`ext/disk-tree`) with 4-buffer CSR arena, squarified Treemap, category/age filters, subtree search, and LRU + idle TTL automatic memory reclamation.
- **Quick Launcher & Zero-UAC Full-Disk Search (`Ctrl+K` / `Alt+Space`)**: standalone `VeloFilesIndexService.exe` Windows service for NTFS MFT/USN & ReFS real-time indexing, multi-instance Named Pipe IPC with retry hardening, stale-binary sync banner, Chinese pinyin & acronym app search, colored file tags, and inline calculator.
- **Resilient File Operations & Windows Shell Integration**: concurrent multi-window transfer queue with **Pause/Resume** & cancel, non-blocking delete/Recycle Bin progress banners with silent-permanent-delete guard, per-window conflict dialogs (`Overwrite` / `Skip` / `Keep both` / `Apply to all`), two-phase atomic Batch Rename with Undo/Redo, background folder size calculation, live drive capacity refresh, and isolated STA COM context menu extensions.
- **Internationalization & Theming**: English & Simplified Chinese (`zh-CN`) live switching, 4 theme presets, 6 accent colors, Windows Mica/Mica Alt backdrop options, bundled Noto Sans SC + system font picker, and centralized semantic visualization tokens.
- **Built-In Whole-App Auto-Updater**: powered by NSH's `nsh/updater` and GitHub Releases (`latest.json`), featuring quiet background checks, optional auto-download with Sidebar update controls, rich What's New release notes modal, SHA-256 verification, and install-now / install-on-quit support.
