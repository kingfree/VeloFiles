// Virtualized Grid view for FileListView with responsive icon size presets, grouping, and drag/drop.
import type { ListRef } from "nsh";
import { cleanup, effect, Image, List, View } from "nsh";
import type { FileEntry } from "explorer-fs";
import {
  canShowShellThumbnail,
  displayEntryName,
  isPreviewableImage,
  isSvgEntry,
  pathToFileUrl,
} from "../../format";
import {
  cancelFileDrag,
  clearSelection,
  compactView,
  finishFileDrag,
  isArchiveView,
  isDropTargetHovered,
  isInlineRenaming,
  isPathBeingDragged,
  paneGridColumnCount,
  paneGridSize,
  paneState,
  registerDropTarget,
  setActivePane,
  showFileExtensions,
  unregisterDropTarget,
  updateFileDrag,
  type PaneId,
} from "../../store";
import { MOTION_CLASSES, TruncatedText } from "../../ui";
import { FileEntryIcon } from "../FileEntryIcon";
import { GitStatusBadgeOverlay } from "../GitStatusBadge";
import { InlineRenameInput } from "../InlineRenameInput";
import { ShellContextMenuHost } from "../ShellContextMenu";
import { GRID_SIZE_METRICS, GroupSectionHeader, type GridListRow } from "./FileListChrome";
import type { IndexedGridListSource } from "./listSources";
import { ArchiveEntryContextMenuItems, EntryContextMenuItems } from "./FileListContextMenus";
import {
  allocateDropSlotId,
  failedThumbnails,
  handleItemPress,
  markThumbnailFailed,
  TagDots,
} from "./fileListInteractions";
import {
  getCachedSvgThumbnail,
  markSvgThumbnailFailed,
  requestSvgThumbnail,
  svgThumbCacheKey,
  svgThumbCacheVersion,
} from "./svgThumbnailCache";
import {
  getCachedShellThumbnail,
  GRID_THUMBNAIL_EDGE,
  markShellThumbnailFailed,
  requestShellThumbnail,
  shellThumbCacheKey,
  shellThumbCacheVersion,
} from "./shellThumbnailCache";
import {
  createMarqueeController,
  estimateGridContentHeight,
  hitTestGridRows,
  MarqueeOverlay,
  wasMarqueeJustEnded,
} from "./marqueeSelection";

function SvgGridThumbnail(props: {
  entry: FileEntry;
  iconSize: number;
  thumbClass: string;
  iconBoxClass: string;
}) {
  const thumbKey = () =>
    svgThumbCacheKey(props.entry.path, props.entry.modifiedMs, props.entry.size);

  effect(() => {
    const e = props.entry;
    const key = svgThumbCacheKey(e.path, e.modifiedMs, e.size);
    if (!getCachedSvgThumbnail(key)) {
      requestSvgThumbnail(e.path, e.modifiedMs, e.size, 256);
    }
  });

  const readyUrl = () => {
    void svgThumbCacheVersion();
    const state = getCachedSvgThumbnail(thumbKey());
    return state?.status === "ready" ? state.url : "";
  };

  return (
    <If
      when={readyUrl().length > 0}
      else={
        <View class={`${props.iconBoxClass} items-center justify-end pb-0.5`}>
          <FileEntryIcon entry={props.entry} size={props.iconSize} />
        </View>
      }
    >
      <View class={`relative ${props.thumbClass} items-center justify-end`}>
        <View
          testID="grid-svg-thumbnail"
          class={`size-full items-center justify-center overflow-hidden rounded-md border border-border/60 bg-white p-1 ${
            props.entry.isHidden ? "opacity-50" : ""
          }`}
        >
          <Image
            src={readyUrl()}
            onError={() =>
              markSvgThumbnailFailed(props.entry.path, props.entry.modifiedMs, props.entry.size)
            }
            class="size-full object-contain"
          />
        </View>
        <GitStatusBadgeOverlay path={props.entry.path} iconSize={props.iconSize} />
      </View>
    </If>
  );
}

function ShellGridThumbnail(props: {
  entry: FileEntry;
  iconSize: number;
  thumbClass: string;
  iconBoxClass: string;
}) {
  const thumbKey = () =>
    shellThumbCacheKey(
      props.entry.path,
      props.entry.modifiedMs,
      props.entry.size,
      GRID_THUMBNAIL_EDGE,
    );

  effect(() => {
    const e = props.entry;
    const key = shellThumbCacheKey(e.path, e.modifiedMs, e.size, GRID_THUMBNAIL_EDGE);
    if (!getCachedShellThumbnail(key)) {
      requestShellThumbnail(e.path, e.modifiedMs, e.size, GRID_THUMBNAIL_EDGE);
    }
  });

  const readyUrl = () => {
    void shellThumbCacheVersion();
    const state = getCachedShellThumbnail(thumbKey());
    return state?.status === "ready" ? state.url : "";
  };

  return (
    <If
      when={readyUrl().length > 0}
      else={
        <View class={`${props.iconBoxClass} items-center justify-end pb-0.5`}>
          <FileEntryIcon entry={props.entry} size={props.iconSize} />
        </View>
      }
    >
      <View class={`relative ${props.thumbClass} items-center justify-end`}>
        <Image
          testID="grid-shell-thumbnail"
          src={readyUrl()}
          onError={() =>
            markShellThumbnailFailed(
              props.entry.path,
              props.entry.modifiedMs,
              props.entry.size,
              GRID_THUMBNAIL_EDGE,
            )
          }
          style={{ objectPosition: "center bottom" }}
          class={`size-full object-contain ${props.entry.isHidden ? "opacity-50" : ""}`}
        />
        <GitStatusBadgeOverlay path={props.entry.path} iconSize={props.iconSize} />
      </View>
    </If>
  );
}

export function FileGridList(props: {
  pane: PaneId;
  rows: IndexedGridListSource;
  isSelected: (path: string) => boolean;
  isFocusCursor: (path: string) => boolean;
  isCut: (path: string) => boolean;
  canDragEntries: () => boolean;
  entryDropDest: (entry: FileEntry) => string;
  entryMenuPaths: (entry: FileEntry) => string[];
  ensureEntrySelectedForMenu: (entry: FileEntry) => void;
  beginEntryDrag: (entry: FileEntry, pageX: number, pageY: number, copyMode: boolean) => void;
  onListRef: (ref: ListRef | undefined) => void;
  onViewportWidth: (w: number) => void;
  onScrollMetrics: (scrollTop: number, viewportHeight: number) => void;
  onToggleGroup: (groupId: string) => void;
  onCollapseAllGroups: () => void;
  onExpandAllGroups: () => void;
}) {
  const pane = () => props.pane;
  const state = () => paneState(pane());
  const gridMetrics = () => GRID_SIZE_METRICS[paneGridSize(pane())];
  let localListRef: ListRef | undefined;
  cleanup(() => {
    localListRef = undefined;
    props.onListRef(undefined);
  });
  const measuredRowHeights = new Map<string, number>();

  const estimatedRowH = () =>
    compactView() ? gridMetrics().compactRowHeight : gridMetrics().rowHeight;

  const marquee = createMarqueeController({
    pane,
    getListRef: () => localListRef,
    hitTest: (rect, viewportWidth) =>
      hitTestGridRows(props.rows, rect, {
        compact: compactView(),
        cols: paneGridColumnCount(pane()),
        viewportWidth,
        estimatedRowHeight: estimatedRowH(),
        measuredHeights: measuredRowHeights,
      }),
    estimateContentHeight: () =>
      estimateGridContentHeight(props.rows, compactView(), estimatedRowH(), measuredRowHeights),
  });

  let lastPath = state().path;
  effect(() => {
    const nextPath = state().path;
    if (nextPath === lastPath) return;
    lastPath = nextPath;
    measuredRowHeights.clear();
    marquee.resetScroll();
  });

  let lastGridLayoutKey = `${compactView()}:${paneGridSize(pane())}:${paneGridColumnCount(pane())}`;
  effect(() => {
    const nextKey = `${compactView()}:${paneGridSize(pane())}:${paneGridColumnCount(pane())}`;
    if (nextKey === lastGridLayoutKey) return;
    lastGridLayoutKey = nextKey;
    measuredRowHeights.clear();
  });

  return (
    <View
      ref={(r) => marquee.setContainerRef(r)}
      onLayout={(e) => {
        const w = e.bounds.size.width;
        const h = e.bounds.size.height;
        if (w > 0) {
          props.onViewportWidth(w);
        }
        marquee.onContainerLayout(w, h);
      }}
      onTouchStartCapture={marquee.onTouchStartCapture}
      onMoveShouldSetResponder={marquee.onMoveShouldSetResponder}
      onResponderTerminationRequest={marquee.onResponderTerminationRequest}
      onResponderGrant={marquee.onResponderGrant}
      onResponderMove={marquee.onResponderMove}
      onResponderRelease={marquee.onResponderRelease}
      onResponderTerminate={marquee.onResponderTerminate}
      class="relative flex-1 min-w-0"
    >
    <List
      ref={(r) => {
        localListRef = r;
        props.onListRef(r);
      }}
      testID={`pane-${pane()}-grid`}
      each={props.rows}
      keyExtractor={(row) => row.id}
      estimatedItemSize={estimatedRowH()}
      onPress={() => {
        if (wasMarqueeJustEnded(pane())) return;
        setActivePane(pane());
        clearSelection(pane());
      }}
      onScroll={(e) => {
        marquee.onScroll(e.offset.y, e.size.height, e.contentSize.height);
        props.onScrollMetrics(e.offset.y, e.size.height);
      }}
      class="flex-1"
      contentClass={compactView() ? "p-2 gap-1.5" : "p-3 gap-2"}
    >
      {(row) => (
        <If
          when={
            row().kind === "group"
              ? (row() as Extract<GridListRow, { kind: "group" }>)
              : undefined
          }
          else={
            <If
              when={
                row().kind === "items"
                  ? (row() as Extract<GridListRow, { kind: "items" }>).items
                  : undefined
              }
            >
              {(items) => (
                <View
                  onLayout={(e) => {
                    const h = e.bounds.size.height;
                    if (h > 0) measuredRowHeights.set(row().id, h);
                  }}
                  class="w-full flex-row items-start gap-2"
                >
                  <Each of={items()} key={(e) => e.path}>
                    {(entry) => {
                      const canAcceptDrop = () => entry().isDir && !isArchiveView(entry().path);
                      let dropSlotId: string | null = null;
                      cleanup(() => {
                        if (dropSlotId) unregisterDropTarget(dropSlotId);
                      });
                      const dropHovered = () =>
                        dropSlotId !== null && isDropTargetHovered(dropSlotId);
                      const dragged = () => isPathBeingDragged(entry().path);
                      const renaming = () => isInlineRenaming(pane(), entry().path);
                      return (
                        <View class="flex-1 min-w-0 overflow-hidden">
                          <ShellContextMenuHost
                            pane={pane()}
                            class="w-full min-w-0 overflow-hidden"
                            getTarget={() =>
                              !isArchiveView(state().path)
                                ? {
                                    paths: props.entryMenuPaths(entry()),
                                    background: false,
                                    context: entry().isDir ? "dir" : "file",
                                  }
                                : null
                            }
                            onBeforeOpen={() => props.ensureEntrySelectedForMenu(entry())}
                            renameEntry={() => entry()}
                            trigger={(onContextMenu) => (
                              <View
                                onContextMenu={onContextMenu}
                                ref={(r) => {
                                  if (!canAcceptDrop()) return;
                                  if (!dropSlotId) {
                                    dropSlotId = allocateDropSlotId(pane(), "grid");
                                  }
                                  registerDropTarget({
                                    id: dropSlotId,
                                    kind: "folder",
                                    priority: 30,
                                    ref: r,
                                    getDestPath: () => props.entryDropDest(entry()),
                                    getLabel: () => entry().name,
                                  });
                                }}
                                accessible={!renaming()}
                                focusable={!renaming()}
                                role="option"
                                accessibilityLabel={entry().name}
                                accessibilityState={{ selected: props.isSelected(entry().path) }}
                                onTouchStart={() => {
                                  if (renaming() || props.canDragEntries()) {
                                    marquee.markEntryTouchStart();
                                  }
                                }}
                                onPress={(e) => {
                                  if (!renaming()) handleItemPress(pane(), entry(), e);
                                }}
                                onMoveShouldSetResponder={(_e, g) =>
                                  !renaming() &&
                                  props.canDragEntries() &&
                                  Math.hypot(g.dx, g.dy) > 6
                                }
                                onResponderGrant={(e) => {
                                  props.beginEntryDrag(
                                    entry(),
                                    e.pageX,
                                    e.pageY,
                                    Boolean(e.modifiers.control),
                                  );
                                  return true;
                                }}
                                onResponderMove={(e) =>
                                  updateFileDrag(
                                    e.pageX,
                                    e.pageY,
                                    Boolean(e.modifiers.control),
                                  )
                                }
                                onResponderRelease={finishFileDrag}
                                onResponderTerminate={cancelFileDrag}
                                onResponderTerminationRequest={() => false}
                                class={`w-full min-w-0 overflow-hidden items-center justify-start rounded-(--radius) border focus-visible:outline-none ${
                                  compactView()
                                    ? "gap-1 px-1.5 py-1.5"
                                    : "gap-1.5 px-2 py-2.5"
                                } ${
                                  dropHovered()
                                    ? "border-primary bg-primary/15"
                                    : props.isSelected(entry().path)
                                      ? props.isFocusCursor(entry().path)
                                        ? "border-primary bg-accent"
                                        : "border-primary/40 bg-accent"
                                      : "border-transparent hover:bg-muted active:bg-accent"
                                } ${
                                  props.isCut(entry().path) || dragged() ? "opacity-45" : ""
                                } ${MOTION_CLASSES.hoverWash}`}
                              >
                                <If
                                  when={isSvgEntry(entry()) && !isArchiveView(entry().path)}
                                  else={
                                    <If
                                      when={
                                        canShowShellThumbnail(entry()) &&
                                        !isArchiveView(entry().path)
                                      }
                                      else={
                                        <If
                                          when={
                                            isPreviewableImage(entry()) &&
                                            !isArchiveView(entry().path) &&
                                            !failedThumbnails()[entry().path]
                                          }
                                          else={
                                            <View
                                              class={`${gridMetrics().iconBoxClass} items-center justify-end pb-0.5`}
                                            >
                                              <FileEntryIcon
                                                entry={entry()}
                                                size={gridMetrics().iconSize}
                                              />
                                            </View>
                                          }
                                        >
                                          <View
                                            class={`relative ${gridMetrics().thumbClass} items-center justify-end`}
                                          >
                                            <Image
                                              src={pathToFileUrl(entry().path)}
                                              onError={() => markThumbnailFailed(entry().path)}
                                              style={{ objectPosition: "center bottom" }}
                                              class={`size-full object-contain ${
                                                entry().isHidden ? "opacity-50" : ""
                                              }`}
                                            />
                                            <GitStatusBadgeOverlay
                                              path={entry().path}
                                              iconSize={gridMetrics().iconSize}
                                            />
                                          </View>
                                        </If>
                                      }
                                    >
                                      <ShellGridThumbnail
                                        entry={entry()}
                                        iconSize={gridMetrics().iconSize}
                                        thumbClass={gridMetrics().thumbClass}
                                        iconBoxClass={gridMetrics().iconBoxClass}
                                      />
                                    </If>
                                  }
                                >
                                  <SvgGridThumbnail
                                    entry={entry()}
                                    iconSize={gridMetrics().iconSize}
                                    thumbClass={gridMetrics().thumbClass}
                                    iconBoxClass={gridMetrics().iconBoxClass}
                                  />
                                </If>
                                <If
                                  when={renaming()}
                                  else={
                                    <View class="min-h-8 w-full min-w-0 overflow-hidden flex-row items-start justify-center gap-1">
                                      <TagDots path={entry().path} />
                                      <TruncatedText
                                        text={displayEntryName(entry(), showFileExtensions())}
                                        tooltipText={entry().name}
                                        maxLines={4}
                                        class="min-w-0 flex-1 overflow-hidden line-clamp-4 text-center text-xs leading-4 text-foreground"
                                      />
                                    </View>
                                  }
                                >
                                  <View class="w-full min-w-0">
                                    <InlineRenameInput entry={entry()} variant="grid" />
                                  </View>
                                </If>
                              </View>
                            )}
                          >
                            {(shell) => (
                              <If
                                when={isArchiveView(state().path)}
                                else={
                                  <EntryContextMenuItems
                                    pane={pane()}
                                    entry={entry}
                                    shell={shell}
                                  />
                                }
                              >
                                <ArchiveEntryContextMenuItems
                                  pane={pane()}
                                  entry={entry}
                                />
                              </If>
                            )}
                          </ShellContextMenuHost>
                        </View>
                      );
                    }}
                  </Each>
                  <If when={items().length < paneGridColumnCount(pane())}>
                    <Each
                      of={Array.from({
                        length: Math.max(0, paneGridColumnCount(pane()) - items().length),
                      })}
                      key={(_, i) => `pad-${i}`}
                    >
                      {() => <View class="flex-1 min-w-0" />}
                    </Each>
                  </If>
                </View>
              )}
            </If>
          }
        >
          {(grp) => (
            <View
              onLayout={(e) => {
                const h = e.bounds.size.height;
                if (h > 0) measuredRowHeights.set(grp().id, h);
              }}
            >
              <GroupSectionHeader
                groupId={grp().groupId}
                label={grp().label}
                count={grp().count}
                collapsed={grp().collapsed}
                onToggle={() => props.onToggleGroup(grp().groupId)}
                onCollapseAll={props.onCollapseAllGroups}
                onExpandAll={props.onExpandAllGroups}
              />
            </View>
          )}
        </If>
      )}
    </List>
    <MarqueeOverlay pane={pane()} rect={marquee.visualRect} />
    </View>
  );
}
