// Bounded, concurrency-limited async thumbnail cache for entries whose poster comes from Windows
// Shell (videos, plus any format an installed codec or thumbnail pack provides). The shell returns
// the same image File Explorer shows, via `OsShell.fileThumbnail`, as a small base64 JPEG data URI.
import { signal } from "nsh";
import { OsShell } from "os-shell";

const MAX_CACHE_ENTRIES = 240;
const MAX_CONCURRENCY = 2;

/** Grid cells are at most ~128 logical px, so 256 covers 2x displays without wasting cache. */
export const GRID_THUMBNAIL_EDGE = 256;
/** The Details pane header is much larger and benefits from a sharper poster. */
export const DETAILS_THUMBNAIL_EDGE = 512;

export type ShellThumbnailState = { status: "ready"; url: string } | { status: "failed" };

interface PendingJob {
  key: string;
  path: string;
  maxEdge: number;
}

const cache = new Map<string, ShellThumbnailState>();
const inFlight = new Set<string>();
const queue: PendingJob[] = [];
let activeCount = 0;

const _version = signal(0);

/** Reactive signal incremented whenever any queued shell thumbnail settles. */
export const shellThumbCacheVersion = () => _version();

export function shellThumbCacheKey(
  path: string,
  modifiedMs: number,
  size: number,
  maxEdge: number,
): string {
  return `${path.toLowerCase()}\0${modifiedMs}\0${size}\0${maxEdge}`;
}

export function getCachedShellThumbnail(key: string): ShellThumbnailState | undefined {
  const hit = cache.get(key);
  if (!hit) return undefined;
  // Refresh LRU recency
  cache.delete(key);
  cache.set(key, hit);
  return hit;
}

function storeResult(key: string, value: ShellThumbnailState) {
  if (cache.has(key)) {
    cache.delete(key);
  } else if (cache.size >= MAX_CACHE_ENTRIES) {
    const oldest = cache.keys().next().value;
    if (oldest !== undefined) cache.delete(oldest);
  }
  cache.set(key, value);
  _version.update((n) => n + 1);
}

function pumpQueue() {
  while (activeCount < MAX_CONCURRENCY && queue.length > 0) {
    const job = queue.shift()!;
    activeCount += 1;
    void OsShell.fileThumbnail(job.path, job.maxEdge)
      .then((url) => {
        storeResult(job.key, url ? { status: "ready", url } : { status: "failed" });
      })
      .catch(() => {
        storeResult(job.key, { status: "failed" });
      })
      .finally(() => {
        inFlight.delete(job.key);
        activeCount -= 1;
        pumpQueue();
      });
  }
}

/** Queues a background Windows Shell thumbnail extraction for a local file. */
export function requestShellThumbnail(
  path: string,
  modifiedMs: number,
  size: number,
  maxEdge: number,
): void {
  const key = shellThumbCacheKey(path, modifiedMs, size, maxEdge);
  if (cache.has(key) || inFlight.has(key)) return;
  inFlight.add(key);
  queue.push({ key, path, maxEdge });
  pumpQueue();
}

export function markShellThumbnailFailed(
  path: string,
  modifiedMs: number,
  size: number,
  maxEdge: number,
): void {
  storeResult(shellThumbCacheKey(path, modifiedMs, size, maxEdge), { status: "failed" });
}
