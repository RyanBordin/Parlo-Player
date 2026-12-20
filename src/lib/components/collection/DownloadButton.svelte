<script lang="ts">
  // Download button of album, playlist and Favorites pages (spec 10.1): an
  // arrow → a ring that fills while the songs download → a filled arrow
  // when everything is saved. Clicked once downloaded, it offers "Remove
  // download".
  import ArrowDownToLine from "@lucide/svelte/icons/arrow-down-to-line";
  import CircleX from "@lucide/svelte/icons/circle-x";
  import type { DownloadKind } from "#lib/api.ts";
  import { downloadedItem, startDownload, stopDownload } from "#lib/downloads.svelte.ts";
  import { describeError } from "#lib/errors.ts";
  import { openMenu } from "#lib/menu/menu.svelte.ts";
  import { m } from "#lib/paraglide/messages.js";
  import { showToast } from "#lib/toasts.svelte.ts";

  let {
    kind,
    id,
    size = 44,
    disabled = false,
  }: {
    kind: DownloadKind;
    /** Empty for Favorites. */
    id: string;
    size?: number;
    disabled?: boolean;
  } = $props();

  const RING = 18;
  const CIRCUMFERENCE = 2 * Math.PI * RING;

  let item = $derived(downloadedItem(kind, id));
  /** Until the backend answers the first click. */
  let starting = $state(false);
  let complete = $derived(item !== undefined && item.downloadedCount >= item.songCount);
  let progress = $derived(item && item.songCount > 0 ? item.downloadedCount / item.songCount : 0);
  let label = $derived(
    complete
      ? m.download_done()
      : item || starting
        ? m.download_progress({ done: item?.downloadedCount ?? 0, total: item?.songCount ?? 0 })
        : m.download_start(),
  );

  async function onclick(event: MouseEvent) {
    if (item) {
      openMenu(event, () => ({
        groups: [[{ kind: "action", label: m.menu_remove_download(), icon: CircleX, run: () => stopDownload(kind, id) }]],
      }));
      return;
    }
    starting = true;
    try {
      await startDownload(kind, id);
    } catch (e) {
      showToast(describeError(e).message);
    } finally {
      starting = false;
    }
  }
</script>

<button
  type="button"
  class="download"
  class:complete
  style:--size={`${size}px`}
  {onclick}
  {disabled}
  aria-label={label}
  title={label}
  aria-haspopup={item ? "menu" : undefined}
>
  {#if (item || starting) && !complete}
    <svg class="ring" viewBox="0 0 44 44" aria-hidden="true">
      <circle cx="22" cy="22" r={RING} class="track" />
      <circle
        cx="22"
        cy="22"
        r={RING}
        class="fill"
        stroke-dasharray={CIRCUMFERENCE}
        stroke-dashoffset={CIRCUMFERENCE * (1 - progress)}
      />
    </svg>
  {/if}
  <ArrowDownToLine size={complete ? 18 : 20} strokeWidth={complete ? 2.5 : 2} />
</button>

<style>
  .download {
    position: relative;
    width: var(--size);
    height: var(--size);
    flex: none;
    display: grid;
    place-items: center;
    border: none;
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
  }

  .download:not(:disabled):hover {
    color: var(--color-text);
  }

  /* Everything saved: the arrow on a filled circle in the accent color. */
  .download.complete::before {
    content: "";
    position: absolute;
    inset: 18%;
    border-radius: var(--radius-pill);
    background: var(--color-accent);
  }

  .download.complete {
    color: var(--color-text);
  }

  .download.complete :global(svg) {
    position: relative;
  }

  .ring {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    transform: rotate(-90deg);
  }

  .ring circle {
    fill: none;
    stroke-width: 2.5;
  }

  .ring .track {
    stroke: var(--color-border);
  }

  .ring .fill {
    stroke: var(--color-accent-text);
    stroke-linecap: round;
    transition: stroke-dashoffset var(--transition-fast);
  }

  .download:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
</style>
