import type { FileEntry, FileKind } from "explorer-fs";
import { OsShell } from "os-shell";
import { t } from "./i18n";
import type { IconName, IconTone } from "./ui";

export type SortKey = "name" | "modified" | "kind" | "size";
export type SortDir = "asc" | "desc";
export type GroupByKey = "none" | "name" | "modified" | "kind" | "size";

export interface EntryGroup {
  id: string;
  label: string;
  items: FileEntry[];
}

/** Returns the display label for an entry, optionally hiding file extensions (while preserving dotfiles). */
export function displayEntryName(entry: FileEntry, showExtensions: boolean): string {
  if (entry.isDir || showExtensions) return entry.name;
  const lastDot = entry.name.lastIndexOf(".");
  if (lastDot <= 0) return entry.name;
  return entry.name.slice(0, lastDot);
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "0 B";
  if (bytes < 1024) return `${Math.floor(bytes)} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let val = bytes / 1024;
  let idx = 0;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  // Match Windows File Explorer (`StrFormatByteSizeEx` with truncation) so 399.93 GB shows as 399 GB.
  if (val >= 100) {
    return `${Math.floor(val + 1e-9)} ${units[idx]}`;
  }
  if (val >= 10) {
    return `${(Math.floor(val * 10 + 1e-9) / 10).toFixed(1)} ${units[idx]}`;
  }
  return `${(Math.floor(val * 100 + 1e-9) / 100).toFixed(2)} ${units[idx]}`;
}

export function formatDate(ms: number): string {
  if (!ms || !Number.isFinite(ms)) return "—";
  const d = new Date(ms);
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return `${y}-${m}-${day} ${hh}:${mm}`;
}

export function kindLabel(entry: FileEntry): string {
  if (entry.isDir) return t("kind.folder");
  if (entry.extension) return t("kind.extFile", { ext: entry.extension.toUpperCase() });
  switch (entry.kind) {
    case "image":
      return t("kind.image");
    case "code":
      return t("kind.code");
    case "document":
      return t("kind.document");
    case "archive":
      return t("kind.archive");
    case "audio":
      return t("kind.audio");
    case "video":
      return t("kind.video");
    case "executable":
      return t("kind.executable");
    default:
      return t("kind.file");
  }
}

export function fileIconFor(kind: FileKind): { name: IconName; tone: IconTone } {
  switch (kind) {
    case "folder":
      return { name: "folder", tone: "folder" };
    case "image":
      return { name: "file-image", tone: "media" };
    case "code":
      return { name: "file-code", tone: "code" };
    case "document":
      return { name: "file-text", tone: "default" };
    case "archive":
      return { name: "file-archive", tone: "archive" };
    case "audio":
      return { name: "file-audio", tone: "media" };
    case "video":
      return { name: "file-video", tone: "media" };
    case "executable":
      return { name: "terminal", tone: "muted" };
    default:
      return { name: "file", tone: "muted" };
  }
}

/** Picks a specific Lucide file icon based on filename, extension, and semantic kind. */
export function fileIconForEntry(entry: FileEntry): { name: IconName; tone: IconTone } {
  if (entry.isDir) return { name: "folder", tone: "folder" };

  const lowerName = entry.name.toLowerCase();
  const ext = entry.extension.toLowerCase();

  if (lowerName.startsWith(".git")) {
    return { name: "git-branch", tone: "archive" };
  }
  if (ext === "lock" || lowerName.endsWith("-lock.json") || lowerName.endsWith("-lock.yaml")) {
    return { name: "file-lock", tone: "muted" };
  }
  if (ext === "3mf") {
    return { name: "file-archive", tone: "archive" };
  }
  switch (ext) {
    case "json":
    case "jsonc":
      return { name: "file-braces", tone: "warning" };
    case "toml":
    case "yaml":
    case "yml":
    case "ini":
    case "cfg":
    case "conf":
    case "env":
      return { name: "file-cog", tone: "muted" };
    case "sh":
    case "bash":
    case "zsh":
    case "ps1":
    case "bat":
    case "cmd":
      return { name: "file-terminal", tone: "success" };
    case "md":
    case "mdx":
      return { name: "book-open", tone: "primary" };
    case "sql":
    case "db":
    case "sqlite":
    case "sqlite3":
      return { name: "database", tone: "code" };
    case "csv":
    case "tsv":
    case "xls":
    case "xlsx":
      return { name: "file-spreadsheet", tone: "success" };
    case "diff":
    case "patch":
      return { name: "file-diff", tone: "warning" };
    case "ttf":
    case "otf":
    case "woff":
    case "woff2":
      return { name: "file-type", tone: "media" };
    default:
      return fileIconFor(entry.kind);
  }
}

export function quickAccessIcon(id: string): IconName {
  switch (id) {
    case "home":
      return "home";
    case "desktop":
      return "monitor";
    case "downloads":
      return "download";
    case "documents":
      return "file-text";
    case "pictures":
      return "image";
    case "music":
      return "music";
    case "videos":
      return "film";
    default:
      return "folder";
  }
}

export function folderTitleFromPath(path: string): string {
  const clean = path.replace(/[\\/]+$/, "");
  if (!clean) return path || "/";
  const parts = clean.split(/[\\/]/);
  return parts[parts.length - 1] || clean;
}

const PREVIEWABLE_IMAGE_EXTS = new Set([
  "png",
  "jpg",
  "jpeg",
  "gif",
  "webp",
  "svg",
  "bmp",
  "ico",
]);

export function isPreviewableImage(entry: FileEntry): boolean {
  return !entry.isDir && PREVIEWABLE_IMAGE_EXTS.has(entry.extension.toLowerCase());
}

/**
 * Returns true when Windows Shell may hold a poster or preview image for the entry.
 *
 * The shell decides by file type (`IShellItemImageFactory`), so the check only has to rule out
 * what this app already renders itself: raster images and SVG. `video` covers every container
 * `explorer-fs` classifies as video; `file` is the classifier's fallback for unknown
 * extensions, which is where codec and thumbnail packs (K-Lite, Icaros, vendor codecs, ...)
 * register formats this app has never heard of. Entries without a provider fail fast and keep
 * their file icon.
 */
export function canShowShellThumbnail(entry: FileEntry): boolean {
  if (entry.isDir || isSvgEntry(entry) || isPreviewableImage(entry)) return false;
  // 3MF keeps the slicer plate image embedded in the package, not the shell's folder preview.
  if (entry.extension.toLowerCase() === "3mf") return false;
  return entry.kind === "video" || entry.kind === "file";
}

export function isSvgEntry(entry: FileEntry): boolean {
  return !entry.isDir && entry.extension.toLowerCase() === "svg";
}

export function pathToFileUrl(path: string): string {
  const normalized = path.replace(/\\/g, "/");
  const encoded = normalized
    .split("/")
    .map((seg, i) => (i === 0 && /^[A-Za-z]:$/.test(seg) ? seg : encodeURIComponent(seg)))
    .join("/");
  return encoded.startsWith("/") ? `file://${encoded}` : `file:///${encoded}`;
}

/** Converts a `file:` URL (from `Clipboard.readFiles()` or `onFileDrop`) to a local filesystem path. */
export function fileUrlToPath(uri: string): string | null {
  const trimmed = uri.trim();
  if (!trimmed) return null;
  if (!/^file:/i.test(trimmed)) {
    return trimmed;
  }

  let rest = trimmed.replace(/^file:/i, "");
  let uncHost = "";

  if (rest.startsWith("///")) {
    rest = rest.slice(3);
  } else if (rest.startsWith("//")) {
    const withoutSlashes = rest.slice(2);
    const slashIdx = withoutSlashes.indexOf("/");
    if (slashIdx === -1) return null;
    const host = withoutSlashes.slice(0, slashIdx);
    const pathPart = withoutSlashes.slice(slashIdx + 1);
    if (host.toLowerCase() === "localhost") {
      rest = pathPart;
    } else {
      uncHost = host;
      rest = pathPart;
    }
  } else {
    rest = rest.replace(/^\/+/, "");
  }

  let decoded: string;
  try {
    decoded = decodeURIComponent(rest);
  } catch {
    decoded = rest;
  }

  if (uncHost) {
    return `\\\\${uncHost}\\${decoded.replace(/\//g, "\\")}`;
  }
  if (/^[A-Za-z]:/.test(decoded)) {
    return decoded.replace(/\//g, "\\");
  }
  return decoded.startsWith("/") ? decoded : `/${decoded}`;
}

/** Deduplicates and converts a list of `file:` URLs into valid local paths. */
export function fileUrlsToPaths(uris: readonly string[]): string[] {
  const out: string[] = [];
  const seen = new Set<string>();
  for (const uri of uris) {
    const p = fileUrlToPath(uri);
    if (!p) continue;
    const key = p.toLowerCase();
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(p);
  }
  return out;
}

export function sortEntries(
  entries: FileEntry[],
  key: SortKey,
  dir: SortDir,
  folderSizeLookup?: (entry: FileEntry) => number | null,
): FileEntry[] {
  if (entries.length <= 1) return [...entries];
  const factor = dir === "asc" ? 1 : -1;
  // Single native call computes Windows Explorer logical + locale (pinyin) filename order.
  const nameRanks = OsShell.nameSortRanks(entries.map((e) => e.name));
  const decorated = entries.map((entry, idx) => ({
    entry,
    rank: nameRanks[idx] ?? idx,
  }));
  decorated.sort((a, b) => {
    // Match Windows File Explorer (IShellFolder::CompareIDs): folders precede files in
    // ascending order and follow files in descending order.
    if (a.entry.isDir !== b.entry.isDir) return (a.entry.isDir ? -1 : 1) * factor;
    let cmp = 0;
    switch (key) {
      case "name":
        cmp = a.rank - b.rank;
        break;
      case "modified":
        cmp = a.entry.modifiedMs - b.entry.modifiedMs;
        break;
      case "size": {
        const aSize = a.entry.isDir ? (folderSizeLookup?.(a.entry) ?? -1) : a.entry.size;
        const bSize = b.entry.isDir ? (folderSizeLookup?.(b.entry) ?? -1) : b.entry.size;
        cmp = aSize - bSize;
        break;
      }
      case "kind":
        cmp = kindLabel(a.entry).localeCompare(kindLabel(b.entry));
        break;
    }
    if (cmp !== 0) return cmp * factor;
    return a.rank - b.rank;
  });
  return decorated.map((d) => d.entry);
}

const NAME_BUCKET_ORDER = ["0–9", "A–H", "I–P", "Q–Z", "Other"] as const;
type NameBucketId = (typeof NAME_BUCKET_ORDER)[number];

function nameGroupBucket(name: string): NameBucketId {
  const ch = name.trim().charAt(0).toUpperCase();
  if (!ch) return "Other";
  if (ch >= "0" && ch <= "9") return "0–9";
  if (ch >= "A" && ch <= "H") return "A–H";
  if (ch >= "I" && ch <= "P") return "I–P";
  if (ch >= "Q" && ch <= "Z") return "Q–Z";
  return "Other";
}

function nameBucketLabel(id: NameBucketId): string {
  return id === "Other" ? t("group.other") : id;
}

const MODIFIED_BUCKET_ORDER = [
  "Today",
  "Yesterday",
  "Earlier this week",
  "Last week",
  "Earlier this month",
  "Last month",
  "Earlier this year",
  "A long time ago",
  "Unspecified",
] as const;
type ModifiedBucketId = (typeof MODIFIED_BUCKET_ORDER)[number];

function modifiedGroupBucket(ms: number, nowMs: number): ModifiedBucketId {
  if (!ms || !Number.isFinite(ms)) return "Unspecified";
  const now = new Date(nowMs);
  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const dayMs = 24 * 60 * 60 * 1000;
  if (ms >= startOfToday) return "Today";
  if (ms >= startOfToday - dayMs) return "Yesterday";
  const weekday = (now.getDay() + 6) % 7; // Monday = 0
  const startOfWeek = startOfToday - weekday * dayMs;
  if (ms >= startOfWeek) return "Earlier this week";
  if (ms >= startOfWeek - 7 * dayMs) return "Last week";
  const startOfMonth = new Date(now.getFullYear(), now.getMonth(), 1).getTime();
  if (ms >= startOfMonth) return "Earlier this month";
  const startOfLastMonth = new Date(now.getFullYear(), now.getMonth() - 1, 1).getTime();
  if (ms >= startOfLastMonth) return "Last month";
  const startOfYear = new Date(now.getFullYear(), 0, 1).getTime();
  if (ms >= startOfYear) return "Earlier this year";
  return "A long time ago";
}

function modifiedBucketLabel(id: ModifiedBucketId): string {
  switch (id) {
    case "Today":
      return t("group.today");
    case "Yesterday":
      return t("group.yesterday");
    case "Earlier this week":
      return t("group.earlierThisWeek");
    case "Last week":
      return t("group.lastWeek");
    case "Earlier this month":
      return t("group.earlierThisMonth");
    case "Last month":
      return t("group.lastMonth");
    case "Earlier this year":
      return t("group.earlierThisYear");
    case "A long time ago":
      return t("group.longTimeAgo");
    case "Unspecified":
      return t("group.unspecified");
  }
}

const SIZE_BUCKET_ORDER = [
  "Unspecified",
  "Empty (0 B)",
  "Tiny (0 – 16 KB)",
  "Small (16 KB – 1 MB)",
  "Medium (1 MB – 128 MB)",
  "Large (128 MB – 1 GB)",
  "Huge (> 1 GB)",
] as const;
type SizeBucketId = (typeof SIZE_BUCKET_ORDER)[number];

function sizeGroupBucket(
  entry: FileEntry,
  folderSizeLookup?: (entry: FileEntry) => number | null,
): SizeBucketId {
  const bytes = entry.isDir ? (folderSizeLookup?.(entry) ?? null) : entry.size;
  if (bytes === null || !Number.isFinite(bytes) || bytes < 0) return "Unspecified";
  if (bytes === 0) return "Empty (0 B)";
  if (bytes <= 16 * 1024) return "Tiny (0 – 16 KB)";
  if (bytes <= 1024 * 1024) return "Small (16 KB – 1 MB)";
  if (bytes <= 128 * 1024 * 1024) return "Medium (1 MB – 128 MB)";
  if (bytes <= 1024 * 1024 * 1024) return "Large (128 MB – 1 GB)";
  return "Huge (> 1 GB)";
}

function sizeBucketLabel(id: SizeBucketId): string {
  switch (id) {
    case "Unspecified":
      return t("group.unspecified");
    case "Empty (0 B)":
      return t("group.empty");
    case "Tiny (0 – 16 KB)":
      return t("group.tiny");
    case "Small (16 KB – 1 MB)":
      return t("group.small");
    case "Medium (1 MB – 128 MB)":
      return t("group.medium");
    case "Large (128 MB – 1 GB)":
      return t("group.large");
    case "Huge (> 1 GB)":
      return t("group.huge");
  }
}

/** Groups pre-sorted entries into Windows Explorer-style sections while preserving order within each group. */
export function groupEntries(
  entries: FileEntry[],
  groupBy: GroupByKey,
  folderSizeLookup?: (entry: FileEntry) => number | null,
  nowMs: number = Date.now(),
  groupDir?: SortDir,
): EntryGroup[] {
  if (groupBy === "none" || entries.length === 0) return [];

  const buckets = new Map<string, FileEntry[]>();
  const push = (id: string, entry: FileEntry) => {
    const arr = buckets.get(id);
    if (arr) arr.push(entry);
    else buckets.set(id, [entry]);
  };

  if (groupBy === "name") {
    for (const entry of entries) push(nameGroupBucket(entry.name), entry);
    const order = groupDir === "desc" ? [...NAME_BUCKET_ORDER].reverse() : NAME_BUCKET_ORDER;
    return order.filter((id) => buckets.has(id)).map((id) => ({
      id: `name:${id}`,
      label: nameBucketLabel(id),
      items: buckets.get(id)!,
    }));
  }

  if (groupBy === "modified") {
    for (const entry of entries) push(modifiedGroupBucket(entry.modifiedMs, nowMs), entry);
    const order = groupDir === "asc" ? [...MODIFIED_BUCKET_ORDER].reverse() : MODIFIED_BUCKET_ORDER;
    return order.filter((id) => buckets.has(id)).map((id) => ({
      id: `modified:${id}`,
      label: modifiedBucketLabel(id),
      items: buckets.get(id)!,
    }));
  }

  if (groupBy === "size") {
    for (const entry of entries) push(sizeGroupBucket(entry, folderSizeLookup), entry);
    const order = groupDir === "desc" ? [...SIZE_BUCKET_ORDER].reverse() : SIZE_BUCKET_ORDER;
    return order.filter((id) => buckets.has(id)).map((id) => ({
      id: `size:${id}`,
      label: sizeBucketLabel(id),
      items: buckets.get(id)!,
    }));
  }

  // groupBy === "kind"
  const folderLabel = t("kind.folder");
  const factor = groupDir === "desc" ? -1 : 1;
  for (const entry of entries) push(kindLabel(entry), entry);
  const labels = Array.from(buckets.keys()).sort((a, b) => {
    if (a === folderLabel && b !== folderLabel) return -1 * factor;
    if (b === folderLabel && a !== folderLabel) return 1 * factor;
    return a.localeCompare(b) * factor;
  });
  return labels.map((label) => ({
    id: `kind:${label}`,
    label,
    items: buckets.get(label)!,
  }));
}
