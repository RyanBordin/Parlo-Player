// Offline downloads (spec 10): what the user downloaded, read again from the
// backend whenever it says something changed (a file saved, an item added).
import { listen } from "@tauri-apps/api/event";
import {
  DOWNLOADS_CHANGED_EVENT,
  downloadItem,
  getDownloadItems,
  getDownloadTotals,
  getDownloadedSongIds,
  getDownloadStatus,
  removeDownload,
  setDownloadsPaused,
  setNetworkMetered,
  type DownloadItem,
  type DownloadKind,
  type DownloadStatus,
  type DownloadTotals,
} from "#lib/api.ts";

export const downloads = $state<{
  items: DownloadItem[];
  totals: DownloadTotals | null;
  songIds: Set<string>;
  status: DownloadStatus | null;
}>({
  items: [],
  totals: null,
  /** Songs with a file saved: the "downloaded" badge. */
  songIds: new Set(),
  /** Paused, waiting for Wi-Fi or for space; the free space. */
  status: null,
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
    watchNetwork();
    await refreshDownloads();
  })();
  return listening;
}

export async function refreshDownloads(): Promise<void> {
  const [items, totals, songIds, status] = await Promise.all([
    getDownloadItems(),
    getDownloadTotals(),
    getDownloadedSongIds(),
    getDownloadStatus(),
  ]);
  downloads.items = items;
  downloads.totals = totals;
  downloads.songIds = new Set(songIds);
  downloads.status = status;
}

/** "Pause" / "Resume" of the Downloads page. */
export async function pauseDownloads(paused: boolean): Promise<void> {
  await setDownloadsPaused(paused);
  await refreshDownloads();
}

/** Android's web view tells the connection type (Network Information API). */
type Connection = EventTarget & { type?: string };

/**
 * "Wi-Fi only" (spec 6.10): tells the backend whenever the phone moves
 * between Wi-Fi and mobile data. Where the type is unknown (desktop), the
 * network counts as not metered.
 */
function watchNetwork(): void {
  const connection = (navigator as Navigator & { connection?: Connection }).connection;
  if (!connection) return;
  const report = () => {
    setNetworkMetered(connection.type === "cellular").catch((e) => console.error("downloads: could not report the network", e));
  };
  connection.addEventListener("change", report);
  report();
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
