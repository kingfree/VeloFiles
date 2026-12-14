import { Image, resource, Scroll, signal, View } from "nsh";
import type { FileEntry } from "explorer-fs";
import { FilePreview } from "file-preview";
import { OsShell } from "os-shell";
import {
  canShowShellThumbnail,
  folderTitleFromPath,
  formatBytes,
  formatDate,
  isPreviewableImage,
  isSvgEntry,
  kindLabel,
  pathToFileUrl,
} from "../format";
import { t } from "../i18n";
import { FileEntryIcon } from "./FileEntryIcon";
import { Model3dViewer } from "./Model3dViewer";
import { DETAILS_THUMBNAIL_EDGE } from "./file-list/shellThumbnailCache";
import {
  activeDialog,
  archivePasswordsVersion,
  currentPath,
  getArchivePassword,
  isArchiveView,
  isBrowsableArchivePath,
  launcherOpen,
  openArchiveInExplorer,
  openEntry,
  openQuickLook,
  parseArchiveViewPath,
  previewDetailsPane3d,
  previewDetailsPaneText,
  primarySelectedEntry,
  propertiesEntry,
  quickLookEntry,
  rawEntries,
  selectedEntries,
  settingsOpen,
} from "../store";
import { Badge, Button, Icon, Separator, Text } from "../ui";

function is3dModelEntry(entry: FileEntry): boolean {
  if (entry.isDir) return false;
  const ext = entry.extension.toLowerCase();
  return ext === "stl" || ext === "obj" || ext === "glb" || ext === "gltf";
}

function fmtDim(v: number): string {
  if (v >= 100) return v.toFixed(1);
  if (v >= 10) return v.toFixed(2);
  return v.toFixed(3);
}

function PropertyRow(props: { label: string; value: string; mono?: boolean }) {
  return (
    <View class="gap-0.5">
      <Text class="text-xs text-muted-foreground">{props.label}</Text>
      <Text
        class={`select-text line-clamp-3 text-xs text-foreground ${props.mono ? "font-mono" : ""}`}
      >
        {props.value}
      </Text>
    </View>
  );
}

export function DetailsPane() {
  const imageMeta = signal<Record<string, { width: number; height: number }>>({});
  const imageFailed = signal<Record<string, boolean>>({});

  const textPreview = resource(
    () => {
      if (!previewDetailsPaneText()) return undefined;
      const entry = primarySelectedEntry();
      if (!entry || entry.isDir || entry.size === 0 || isArchiveView(entry.path)) return undefined;
      const ext = entry.extension.toLowerCase();
      if (
        entry.kind === "image" ||
        entry.kind === "audio" ||
        entry.kind === "video" ||
        entry.kind === "archive" ||
        entry.kind === "executable" ||
        ext === "3mf" ||
        is3dModelEntry(entry) ||
        ext === "pdf"
      ) {
        return undefined;
      }
      return entry.path;
    },
    async (path) => FilePreview.readText(path, 8192),
  );

  const embeddedThumb = resource(
    () => {
      const entry = primarySelectedEntry();
      if (!entry || entry.isDir || isArchiveView(entry.path)) return undefined;
      if (entry.extension.toLowerCase() === "3mf") return entry.path;
      return undefined;
    },
    async (path) => FilePreview.thumbnailUrl(path),
  );

  const shellThumb = resource(
    () => {
      const entry = primarySelectedEntry();
      if (!entry || isArchiveView(entry.path) || !canShowShellThumbnail(entry)) {
        return undefined;
      }
      return `${entry.path}\0${entry.modifiedMs}\0${entry.size}`;
    },
    async (key) => {
      const path = key.split("\0")[0] ?? "";
      return (await OsShell.fileThumbnail(path, DETAILS_THUMBNAIL_EDGE)) ?? "";
    },
  );

  const svgPreview = resource(
    () => {
      const entry = primarySelectedEntry();
      if (!entry || entry.isDir || isArchiveView(entry.path) || !isSvgEntry(entry)) {
        return undefined;
      }
      return `${entry.path}\0${entry.modifiedMs}\0${entry.size}`;
    },
    async (key) => {
      const path = key.split("\0")[0] ?? "";
      return FilePreview.renderSvg(path, 512);
    },
  );

  const archiveImageRes = resource(
    () => {
      const entry = primarySelectedEntry();
      if (!entry || entry.isDir || !isArchiveView(entry.path) || !isPreviewableImage(entry)) {
        return undefined;
      }
      const parsed = parseArchiveViewPath(entry.path);
      return parsed && parsed.innerPath
        ? { ...parsed, pwVer: archivePasswordsVersion() }
        : undefined;
    },
    async (req) => {
      const res = await FilePreview.inspectArchiveEntry(
        req.archivePath,
        req.innerPath,
        1024,
        getArchivePassword(req.archivePath),
      );
      return {
        fileUrl: res.fileUrl,
        width: res.svgWidth,
        height: res.svgHeight,
      };
    },
  );

  const model3dRes = resource(
    () => {
      if (!previewDetailsPane3d()) return undefined;
      const entry = primarySelectedEntry();
      if (!entry || isArchiveView(entry.path) || !is3dModelEntry(entry)) return undefined;
      return entry.path;
    },
    async (path) => FilePreview.inspect(path, 1024),
  );

  // Hide embedded WebView while a modal overlay is open to prevent Win32 WebView2 HWND airspace overlap.
  const anyModalOpen = () =>
    Boolean(
      quickLookEntry() ||
        settingsOpen() ||
        propertiesEntry() ||
        activeDialog() ||
        launcherOpen(),
    );

  const previewImageSrc = (entry: FileEntry) => {
    if (isArchiveView(entry.path)) {
      return isPreviewableImage(entry) ? (archiveImageRes()?.fileUrl ?? "") : "";
    }
    if (isSvgEntry(entry)) {
      return svgPreview()?.imageUrl ?? "";
    }
    if (isPreviewableImage(entry)) return pathToFileUrl(entry.path);
    if (canShowShellThumbnail(entry)) return shellThumb() ?? "";
    if (!entry.isDir && entry.extension.toLowerCase() === "3mf") {
      return embeddedThumb() ?? "";
    }
    return "";
  };

  const previewDimensions = (entry: FileEntry): { width: number; height: number } | undefined => {
    if (isSvgEntry(entry)) {
      if (isArchiveView(entry.path)) {
        const res = archiveImageRes();
        if (res && res.width > 0 && res.height > 0) {
          return { width: res.width, height: res.height };
        }
        return undefined;
      }
      const res = svgPreview();
      if (res && res.width > 0 && res.height > 0) {
        return { width: res.width, height: res.height };
      }
      return undefined;
    }
    return imageMeta()[entry.path];
  };

  const folderCount = () => rawEntries().filter((e) => e.isDir).length;
  const fileCount = () => rawEntries().filter((e) => !e.isDir).length;
  const totalBytes = () =>
    rawEntries().reduce((acc, e) => acc + (e.isDir ? 0 : e.size), 0);

  return (
    <Scroll class="flex-1 bg-card" contentClass="p-4 gap-4">
      <If
        when={primarySelectedEntry()}
        else={
          /* Current directory summary when nothing is selected */
          <View class="gap-4">
            <View class="items-center gap-2 pt-2">
              <View class="size-16 items-center justify-center rounded-xl bg-muted/60">
                <Icon name="folder" size={34} tone="folder" />
              </View>
              <Text class="text-center text-sm font-semibold text-foreground">
                {folderTitleFromPath(currentPath())}
              </Text>
              <Badge label={t("detailsPane.currentFolder")} />
            </View>
            <Separator />
            <View class="gap-3">
              <PropertyRow label={t("common.location")} value={currentPath()} mono />
              <PropertyRow
                label={t("detailsPane.contents")}
                value={t("detailsPane.contentsValue", {
                  folders: folderCount(),
                  files: fileCount(),
                })}
              />
              <PropertyRow label={t("detailsPane.filesTotalSize")} value={formatBytes(totalBytes())} />
            </View>
          </View>
        }
      >
        {(entry) => {
          const extraCount = () => selectedEntries().length - 1;
          return (
            <View class="gap-4">
              {/* Header icon / 3D viewport / image thumbnail & name */}
              <View class="items-center gap-2 pt-2">
                <If
                  when={previewDetailsPane3d() && is3dModelEntry(entry())}
                  else={
                    <If
                      when={previewImageSrc(entry()).length > 0 && !imageFailed()[entry().path]}
                      else={
                        <View class="size-16 items-center justify-center rounded-xl bg-muted/60">
                          <FileEntryIcon entry={entry()} size={32} />
                        </View>
                      }
                    >
                      <View
                        testID="details-image-preview"
                        class={`h-44 w-full items-center justify-center overflow-hidden rounded-lg border border-border p-2 ${
                          isSvgEntry(entry()) ? "bg-white" : "bg-background"
                        }`}
                      >
                        <Image
                          src={previewImageSrc(entry())}
                          onLoad={({ size }) => {
                            if (isSvgEntry(entry())) return;
                            const p = entry().path;
                            if (size.width > 0 && size.height > 0) {
                              imageMeta.update((m) => ({ ...m, [p]: size }));
                            }
                          }}
                          onError={() => {
                            const p = entry().path;
                            imageFailed.update((m) => ({ ...m, [p]: true }));
                          }}
                          class="size-full object-contain"
                        />
                      </View>
                    </If>
                  }
                >
                  <View
                    testID="details-3d-preview"
                    class="h-52 w-full overflow-hidden rounded-lg border border-border bg-background"
                  >
                    <If
                      when={model3dRes()?.model3d && !anyModalOpen()}
                      else={
                        <View class="flex-1 items-center justify-center p-4">
                          <Text class="text-xs text-muted-foreground">
                            {anyModalOpen()
                              ? t("detailsPane.preview3dPaused")
                              : model3dRes.state() === "pending"
                                ? t("detailsPane.preview3dLoading")
                                : t("detailsPane.preview3dUnavailable")}
                          </Text>
                        </View>
                      }
                    >
                      <Model3dViewer model={model3dRes()!.model3d!} compact />
                    </If>
                  </View>
                </If>
                <Text
                  class="select-text text-center text-sm font-semibold text-foreground"
                >
                  {entry().name}
                </Text>
                <View class="flex-row items-center gap-1.5">
                  <Badge label={kindLabel(entry())} />
                  <If when={extraCount() > 0}>
                    <Badge label={t("detailsPane.moreSelected", { count: extraCount() })} />
                  </If>
                </View>
              </View>

              <View class="flex-row gap-2">
                <If
                  when={!entry().isDir && isBrowsableArchivePath(entry().path)}
                  else={
                    <>
                      <Button
                        label={t("common.quickLook")}
                        icon="eye"
                        variant="outline"
                        size="sm"
                        class="min-w-0 flex-1 overflow-hidden"
                        onPress={() => openQuickLook(entry())}
                      />
                      <Button
                        label={t("common.open")}
                        icon={entry().isDir ? "folder" : "external-link"}
                        variant="secondary"
                        size="sm"
                        class="min-w-0 flex-1 overflow-hidden"
                        onPress={() => openEntry(entry())}
                      />
                    </>
                  }
                >
                  <Button
                    label={t("detailsPane.browse")}
                    icon="folder-open"
                    variant="outline"
                    size="sm"
                    class="min-w-0 flex-1 overflow-hidden"
                    onPress={() => openArchiveInExplorer(entry().path)}
                  />
                  <Button
                    label={t("common.open")}
                    tooltip={t("common.openInApp")}
                    icon="external-link"
                    variant="secondary"
                    size="sm"
                    class="min-w-0 flex-1 overflow-hidden"
                    onPress={() => OsShell.openExternal(entry().path)}
                  />
                </If>
              </View>

              <Separator />

              {/* Metadata */}
              <View class="gap-3">
                <If when={model3dRes()?.model3d}>
                  {(m) => (
                    <>
                      <PropertyRow
                        label={t("detailsPane.dimensions")}
                        value={`${fmtDim(m().sizeX)} × ${fmtDim(m().sizeY)} × ${fmtDim(m().sizeZ)} ${m().unit}`}
                      />
                      <PropertyRow
                        label={t("detailsPane.geometry")}
                        value={t("detailsPane.geometryValue", {
                          tris: m().triangleCount.toLocaleString(),
                          verts: m().vertexCount.toLocaleString(),
                        })}
                      />
                    </>
                  )}
                </If>
                <If when={previewDimensions(entry())}>
                  {(dims) => (
                    <PropertyRow
                      label={t("detailsPane.dimensions")}
                      value={`${dims().width} × ${dims().height} px`}
                    />
                  )}
                </If>
                <If when={!entry().isDir}>
                  <PropertyRow label={t("common.size")} value={formatBytes(entry().size)} />
                </If>
                <PropertyRow label={t("common.dateModified")} value={formatDate(entry().modifiedMs)} />
                <PropertyRow label={t("common.path")} value={entry().path} mono />
              </View>

              {/* Quick text preview for code/document files */}
              <If when={!entry().isDir && (textPreview() || textPreview.state() === "pending")}>
                <View class="gap-2">
                  <Separator />
                  <View class="flex-row items-center justify-between">
                    <Text class="text-xs font-medium text-muted-foreground">{t("common.preview")}</Text>
                    <If when={textPreview()?.truncated}>
                      <Text class="text-xs text-muted-foreground">{t("detailsPane.first8kb")}</Text>
                    </If>
                  </View>
                  <If
                    when={textPreview.state() === "pending" && !textPreview()}
                    else={
                      <If
                        when={textPreview()?.isBinary}
                        else={
                          <View class="max-h-64 rounded-(--radius) border border-border bg-background p-2.5 overflow-hidden">
                            <Text
                              class="select-text font-mono text-xs text-foreground"
                            >
                              {textPreview()?.content ?? ""}
                            </Text>
                          </View>
                        }
                      >
                        <Text class="text-xs text-muted-foreground">
                          {t("detailsPane.binaryUnavailable")}
                        </Text>
                      </If>
                    }
                  >
                    <Text class="text-xs text-muted-foreground">{t("detailsPane.readingPreview")}</Text>
                  </If>
                </View>
              </If>
            </View>
          );
        }}
      </If>
    </Scroll>
  );
}
