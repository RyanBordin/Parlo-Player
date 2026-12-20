// Offline mode (spec 10.4): the backend says when the server stops or
// starts answering. While offline, the server is asked again on a backoff
// and whenever the network or the app comes back; back online, a light sync
// brings what changed meanwhile.
import { listen } from "@tauri-apps/api/event";
import { checkConnection, CONNECTION_CHANGED_EVENT } from "#lib/api.ts";
import { startLightSync } from "#lib/sync.svelte.ts";

export const connection = $state({
  /** The server could not be reached: only downloaded content is usable. */
  offline: false,
});

/** Waits between tries; the last one repeats. */
const RETRY_SECONDS = [5, 10, 30, 60];

let listening: Promise<void> | null = null;

/**
 * Subscribes once for the whole app and asks the server. Resolves after the
 * first answer, so what depends on it (resuming the queue) knows the mode.
 */
export function listenToConnection(): Promise<void> {
  listening ??= (async () => {
    await listen<boolean>(CONNECTION_CHANGED_EVENT, (event) => setOffline(event.payload));
    await check();
  })();
  return listening;
}

async function check(): Promise<void> {
  try {
    setOffline(await checkConnection());
  } catch (e) {
    console.error("connection: could not ask the server", e);
  }
}

let timer: ReturnType<typeof setTimeout> | undefined;
let attempt = 0;

function setOffline(offline: boolean) {
  const wasOffline = connection.offline;
  connection.offline = offline;
  if (offline && !wasOffline) startRetrying();
  if (!offline && wasOffline) {
    stopRetrying();
    startLightSync();
  }
}

function schedule() {
  const seconds = RETRY_SECONDS[Math.min(attempt, RETRY_SECONDS.length - 1)];
  attempt += 1;
  timer = setTimeout(retry, seconds * 1000);
}

async function retry() {
  clearTimeout(timer);
  await check();
  if (connection.offline) schedule();
}

/** The network or the app came back: ask now, and start the waits over. */
function retryNow() {
  if (document.visibilityState !== "visible" || !connection.offline) return;
  attempt = 0;
  retry();
}

function startRetrying() {
  attempt = 0;
  window.addEventListener("online", retryNow);
  document.addEventListener("visibilitychange", retryNow);
  schedule();
}

function stopRetrying() {
  clearTimeout(timer);
  window.removeEventListener("online", retryNow);
  document.removeEventListener("visibilitychange", retryNow);
}
