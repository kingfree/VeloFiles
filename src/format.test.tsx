import { expect, test } from "nsh/test";
import type { FileEntry } from "explorer-fs";
import { OsShell } from "os-shell";
import {
  canShowShellThumbnail,
  displayEntryName,
  fileUrlsToPaths,
  fileUrlToPath,
  groupEntries,
  sortEntries,
} from "./format";

test("decodes file: URLs for Windows paths, Chinese filenames, and UNC shares", () => {
  expect(fileUrlToPath("file:///C:/Users/Test%20User/%E6%96%87%E6%A1%A3.txt")).toBe(
    "C:\\Users\\Test User\\文档.txt",
  );
  expect(fileUrlToPath("file://fileserver/share/models/benchy%20v2.stl")).toBe(
    "\\\\fileserver\\share\\models\\benchy v2.stl",
  );
  expect(
    fileUrlsToPaths([
      "file:///F:/repos/nsh-file-explorer/App.tsx",
      "file:///f:/repos/nsh-file-explorer/App.tsx",
      "",
    ]),
  ).toEqual(["F:\\repos\\nsh-file-explorer\\App.tsx"]);
});

test("sorts folders by calculated size while keeping uncached folders ordered", () => {
  const mk = (name: string, isDir: boolean, size = 0): FileEntry => ({
    name,
    path: `F:\\root\\${name}`,
    isDir,
    isHidden: false,
    size,
    modifiedMs: 1,
    extension: isDir ? "" : "txt",
    kind: isDir ? "folder" : "document",
  });

  const entries = [
    mk("unknown-dir", true),
    mk("small-dir", true),
    mk("large-dir", true),
    mk("file.txt", false, 500),
  ];
  const sizes = new Map<string, number>([
    ["small-dir", 100],
    ["large-dir", 4096],
  ]);

  const desc = sortEntries(entries, "size", "desc", (e) => sizes.get(e.name) ?? null);
  expect(desc.map((e) => e.name)).toEqual(["file.txt", "large-dir", "small-dir", "unknown-dir"]);

  const asc = sortEntries(entries, "size", "asc", (e) => sizes.get(e.name) ?? null);
  expect(asc.map((e) => e.name)).toEqual(["unknown-dir", "small-dir", "large-dir", "file.txt"]);

  // Windows Explorer descending date sort puts newest files first and folders at the bottom
  const datedEntries = [
    { ...mk("older-dir", true), modifiedMs: 100 },
    { ...mk("newer-dir", true), modifiedMs: 200 },
    { ...mk("older.exe", false), modifiedMs: 300 },
    { ...mk("newest.exe", false), modifiedMs: 500 },
  ];
  expect(sortEntries(datedEntries, "modified", "desc").map((e) => e.name)).toEqual([
    "newest.exe",
    "older.exe",
    "newer-dir",
    "older-dir",
  ]);
  expect(sortEntries(datedEntries, "modified", "asc").map((e) => e.name)).toEqual([
    "older-dir",
    "newer-dir",
    "older.exe",
    "newest.exe",
  ]);

  const desktopSample = [
    mk("file10.txt", false),
    mk("file2.txt", false),
    mk("雷神加速器.lnk", false),
    mk("百度网盘.lnk", false),
    mk("飞书.lnk", false),
    mk("Visual Studio Code.lnk", false),
    mk("Visual Studio 2022.lnk", false),
  ];
  const byName = sortEntries(desktopSample, "name", "asc").map((e) => e.name);
  expect(byName.indexOf("file2.txt")).toBeLessThan(byName.indexOf("file10.txt"));
  expect(byName.indexOf("Visual Studio 2022.lnk")).toBeLessThan(
    byName.indexOf("Visual Studio Code.lnk"),
  );
  // Match OS-native collation (CompareStringEx on Windows): Pinyin order on zh-CN systems,
  // locale-native order on en-US CI runners.
  const cjkSample = ["百度网盘.lnk", "飞书.lnk", "雷神加速器.lnk"];
  const nativeRanks = OsShell.nameSortRanks(cjkSample);
  const expectedCjkOrder = cjkSample
    .map((name, i) => ({ name, rank: nativeRanks[i] }))
    .sort((a, b) => a.rank - b.rank)
    .map((x) => x.name);
  expect(byName.filter((n) => cjkSample.includes(n))).toEqual(expectedCjkOrder);
});

test("formats displayEntryName with extension toggle and groups entries like Windows Explorer", () => {
  const mk = (overrides: Partial<FileEntry>): FileEntry => ({
    name: "file.txt",
    path: "C:\\demo\\file.txt",
    isDir: false,
    isHidden: false,
    size: 0,
    modifiedMs: 0,
    extension: "txt",
    kind: "document",
    ...overrides,
  });

  const file = mk({ name: "report.pdf", extension: "pdf" });
  const multiDot = mk({ name: "archive.tar.gz", extension: "gz" });
  const dotfile = mk({ name: ".gitignore", extension: "" });
  const folder = mk({ name: "v1.2.3", isDir: true, extension: "", kind: "folder" });

  expect(displayEntryName(file, true)).toBe("report.pdf");
  expect(displayEntryName(file, false)).toBe("report");
  expect(displayEntryName(multiDot, false)).toBe("archive.tar");
  expect(displayEntryName(dotfile, false)).toBe(".gitignore");
  expect(displayEntryName(folder, false)).toBe("v1.2.3");

  const now = new Date(2026, 11, 6, 14, 0, 0).getTime();
  const day = 24 * 60 * 60 * 1000;
  const entries: FileEntry[] = [
    mk({ name: "Docs", path: "C:\\d\\Docs", isDir: true, extension: "", kind: "folder", modifiedMs: now - 1000 }),
    mk({ name: "01-intro.md", path: "C:\\d\\01-intro.md", extension: "md", size: 0, modifiedMs: now - day }),
    mk({ name: "alpha.txt", path: "C:\\d\\alpha.txt", extension: "txt", size: 4096, modifiedMs: now - 2 * day }),
    mk({ name: "notes.txt", path: "C:\\d\\notes.txt", extension: "txt", size: 500_000, modifiedMs: now - 20 * day }),
    mk({ name: "zebra.png", path: "C:\\d\\zebra.png", extension: "png", kind: "image", size: 5_000_000, modifiedMs: now - 400 * day }),
    mk({ name: "中文.txt", path: "C:\\d\\中文.txt", extension: "txt", size: 200_000_000, modifiedMs: 0 }),
  ];

  expect(groupEntries(entries, "none", undefined, now)).toEqual([]);

  const byName = groupEntries(entries, "name", undefined, now);
  expect(byName.map((g) => g.label)).toEqual(["0–9", "A–H", "I–P", "Q–Z", "Other"]);
  expect(groupEntries(entries, "name", undefined, now, "desc").map((g) => g.label)).toEqual([
    "Other",
    "Q–Z",
    "I–P",
    "A–H",
    "0–9",
  ]);
  expect(groupEntries(entries, "modified", undefined, now, "asc").map((g) => g.id)).toEqual([
    "modified:Unspecified",
    "modified:A long time ago",
    "modified:Last month",
    "modified:Earlier this week",
    "modified:Yesterday",
    "modified:Today",
  ]);

  const byKind = groupEntries(entries, "kind", undefined, now);
  expect(byKind[0].label).toBe("Folder");
  expect(byKind.map((g) => g.label)).toEqual(["Folder", "MD File", "PNG File", "TXT File"]);

  const bySize = groupEntries(entries, "size", undefined, now);
  expect(bySize.map((g) => g.label)).toEqual([
    "Unspecified",
    "Empty (0 B)",
    "Tiny (0 – 16 KB)",
    "Small (16 KB – 1 MB)",
    "Medium (1 MB – 128 MB)",
    "Large (128 MB – 1 GB)",
  ]);

  const byMod = groupEntries(entries, "modified", undefined, now);
  expect(byMod.map((g) => g.label)).toEqual([
    "Today",
    "Yesterday",
    "Earlier this week",
    "Last month",
    "A long time ago",
    "Unspecified",
  ]);
});

test("asks Windows Shell for posters on videos and unclassified file types", () => {
  const mk = (name: string, kind: FileEntry["kind"], isDir = false): FileEntry => ({
    name,
    path: `C:\\media\\${name}`,
    isDir,
    isHidden: false,
    size: 1,
    modifiedMs: 1,
    extension: isDir ? "" : (name.split(".").pop() ?? "").toLowerCase(),
    kind: isDir ? "folder" : kind,
  });

  // Videos (whatever container the classifier recognises) and unknown types that a codec or
  // thumbnail pack may have registered a provider for.
  expect(canShowShellThumbnail(mk("a.mp4", "video"))).toBe(true);
  expect(canShowShellThumbnail(mk("b.mkv", "video"))).toBe(true);
  expect(canShowShellThumbnail(mk("c.rmvb", "video"))).toBe(true);
  expect(canShowShellThumbnail(mk("d.xyz", "file"))).toBe(true);

  // Everything this app renders itself, or that never has a poster, keeps its icon.
  expect(canShowShellThumbnail(mk("e.png", "image"))).toBe(false);
  expect(canShowShellThumbnail(mk("f.svg", "image"))).toBe(false);
  expect(canShowShellThumbnail(mk("g.txt", "document"))).toBe(false);
  expect(canShowShellThumbnail(mk("h.rs", "code"))).toBe(false);
  expect(canShowShellThumbnail(mk("i.zip", "archive"))).toBe(false);
  // 3MF has its own embedded slicer preview in the Details pane.
  expect(canShowShellThumbnail(mk("model.3mf", "file"))).toBe(false);
  expect(canShowShellThumbnail(mk("j.mp3", "audio"))).toBe(false);
  expect(canShowShellThumbnail(mk("k.exe", "executable"))).toBe(false);
  expect(canShowShellThumbnail(mk("clips", "folder", true))).toBe(false);
});
