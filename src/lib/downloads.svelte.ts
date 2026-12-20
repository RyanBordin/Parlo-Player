// Offline downloads (spec 10): what the user downloaded, read again from the
// backend whenever it says something changed (a file saved, an item added).
import { listen } from "@tauri-apps/api/event";
import {
  DOWNLOADS_CHANGED_EVENT,
  downloadItem,
  getDownloadItems,
  getDownloadTotals,
  getDownloadedSongIds,
  removeDownload,
  type DownloadItem,
  type DownloadKind,
  type DownloadTotals,
} from "#lib/api.ts";

export const downloads = $state<{ items: DownloadItem[]; totals: DownloadTotals | null; songIds: Set<string> }>({
  items: [],
  totals: null,
  /** Songs with a file saved: the "downloaded" badge. */
  songIds: new Set(),
});

/** Several changes in a row (each file saved) are read once. */
const REFRESH_MS = 300;

let listening: Promise<void> | null = null;
let refreshTimer: ReturnType<typeof setTimeout> | undefined;

/** Subscribes once for the whole app and reads the downloads. */
export function listenToDownloads(): Promise<void> {
  listening ??= (async () => {
    await listen(DOWNLOADS_CHANGED_EVENT, () => {
      clearTimeout(refreshTimer);
      refreshTimer = setTimeout(refreshDownloads, REFRESH_MS);
    });
    await refreshDownloads();
  })();
  return listening;
}

export async function refreshDownloads(): Promise<void> {
  const [items, totals, songIds] = await Promise.all([getDownloadItems(), getDownloadTotals(), getDownloadedSongIds()]);
  downloads.items = items;
  downloads.totals = totals;
  downloads.songIds = new Set(songIds);
}

/** The item as downloaded, if the user downloaded it. */
export function downloadedItem(kind: DownloadKind, itemId: string): DownloadItem | undefined {
  const id = kind === "favorites" ? "" : itemId;
  return downloads.items.find((item) => item.kind === kind && item.itemId === id);
}

export function isSongDownloaded(id: string): boolean {
  return downloads.songIds.has(id);
}

export async function startDownload(kind: DownloadKind, itemId: string): Promise<void> {
  await downloadItem(kind, itemId);
  await refreshDownloads();
}

export async function stopDownload(kind: DownloadKind, itemId: string): Promise<void> {
  await removeDownload(kind, itemId);
  await refreshDownloads();
}
