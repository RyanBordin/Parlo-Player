<script lang="ts">
  // Downloads (spec 6.8): the offline library, after YouTube Music's
  // downloads. Space used and progress, Play all / Awesome Mix over every
  // song saved, pill filters, then the downloaded items, last downloaded
  // first. Works the same with or without connection.
  import ArrowDownToLine from "@lucide/svelte/icons/arrow-down-to-line";
  import CircleX from "@lucide/svelte/icons/circle-x";
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import Heart from "@lucide/svelte/icons/heart";
  import Music from "@lucide/svelte/icons/music";
import Pause from "@lucide/svelte/icons/pause";
  import Play from "@lucide/svelte/icons/play";
  import { getSongRows, playContext, playMix, type DownloadItem, type TrackListSong } from "#lib/api.ts";
  import Cover from "#lib/components/Cover.svelte";
  import MixIcon from "#lib/components/icons/MixIcon.svelte";
  import TrackList from "#lib/components/TrackList.svelte";
  import { downloads, pauseDownloads, refreshDownloads, stopDownload } from "#lib/downloads.svelte.ts";
  import { describeError, type ErrorMessage } from "#lib/errors.ts";
  import { formatBytes, formatSongCount } from "#lib/format.ts";
  import { openMenu, type MenuSpec } from "#lib/menu/menu.svelte.ts";
  import { albumMenu, playlistMenuById } from "#lib/menu/menus.ts";
  import { m } from "#lib/paraglide/messages.js";

  type Filter = "all" | "playlists" | "albums" | "songs";

  const FILTERS: { id: Filter; label: () => string }[] = [
    { id: "all", label: m.downloads_filter_all },
    { id: "playlists", label: m.playlists_label },
    { id: "albums", label: m.nav_albums },
    { id: "songs", label: m.nav_songs },
  ];

  let filter = $state<Filter>("all");
  let error = $state<ErrorMessage | null>(null);
  /** The rows of the songs saved, for the Songs filter. */
  let songRows = $state<TrackListSong[]>([]);

  let totals = $derived(downloads.totals);
  let songIds = $derived([...downloads.songIds]);
  let favorites = $derived(downloads.items.find((item) => item.kind === "favorites"));
  let looseSongs = $derived(downloads.items.filter((item) => item.kind === "song"));
  /** Favorites first (spec 6.8), then the rest, last downloaded first. */
  let collections = $derived(
    downloads.items.filter(
      (item) =>
        (item.kind === "album" && filter !== "playlists") || (item.kind === "playlist" && filter !== "albums"),
    ),
  );
  let empty = $derived(downloads.items.length === 0);
  let work = $derived(downloads.status);
  /** Share of the disk the downloads take, of what they could take (used + free). */
  let usedShare = $derived(
    totals && work?.freeBytes != null && totals.size + work.freeBytes > 0
      ? totals.size / (totals.size + work.freeBytes)
      : null,
  );
  /** Why the songs still missing do not download now. */
  let waitReason = $derived.by(() => {
    if (!work || !totals || totals.pending === 0) return null;
    if (work.paused) return m.downloads_paused();
    if (work.lowSpace) return m.downloads_low_space();
    if (work.waitingForWifi) return m.downloads_waiting_wifi();
    return null;
  });

  $effect(() => {
    refreshDownloads().catch(showError);
  });

  // The Songs filter lists every song saved, in the order of the items.
  $effect(() => {
    if (filter !== "songs") return;
    const ids = songIds;
    getSongRows(ids)
      .then((rows) => (songRows = rows))
      .catch(showError);
  });

  function showError(e: unknown) {
    error = describeError(e);
  }

  function togglePause() {
    error = null;
    pauseDownloads(!work?.paused).catch(showError);
  }

  function playAll() {
    error = null;
    playContext(songIds, 0, m.nav_downloads()).catch(showError);
  }

  function mix() {
    error = null;
    playMix(songIds, m.mix_context({ origin: m.nav_downloads() })).catch(showError);
  }

  function hrefOf(item: DownloadItem): string {
    if (item.kind === "album") return `/albums/${encodeURIComponent(item.itemId)}`;
    if (item.kind === "playlist") return `/playlists/${encodeURIComponent(item.itemId)}`;
    return "/favorites/songs";
  }

  function status(item: DownloadItem): string {
    const count = formatSongCount(item.songCount);
    if (item.downloadedCount < item.songCount) {
      return `${count} • ${m.download_progress({ done: item.downloadedCount, total: item.songCount })}`;
    }
    return `${count} • ${formatBytes(item.size)}`;
  }

  /** The item's own menu (spec 8) with "Remove download". */
  function menuOf(item: DownloadItem): MenuSpec | Promise<MenuSpec> {
    if (item.kind === "album") {
      return albumMenu({ id: item.itemId, name: item.name ?? "", artistId: null });
    }
    if (item.kind === "playlist") {
      return playlistMenuById({ id: item.itemId, name: item.name ?? "", owner: item.subtitle });
    }
    return {
      groups: [[{ kind: "action", label: m.menu_remove_download(), icon: CircleX, run: () => stopDownload(item.kind, item.itemId) }]],
    };
  }
</script>

{#snippet row(item: DownloadItem, href: string | null, name: string, subtitle: string, icon: "heart" | "music" | null)}
  {@const downloading = item.downloadedCount < item.songCount}
  <li class="item" oncontextmenu={(event) => openMenu(event, () => menuOf(item))}>
    <span class="cover">
      {#if icon === "heart"}
        <span class="tile favorites"><Heart size={24} fill="currentColor" /></span>
      {:else if icon === "music"}
        <span class="tile"><Music size={24} /></span>
      {:else}
        <Cover id={item.coverArt} size={56} radius="var(--radius-sm)" />
      {/if}
    </span>
    <span class="text">
      {#if href}
        <a class="name" {href} title={name}>{name}</a>
      {:else}
        <button type="button" class="name" onclick={() => (filter = "songs")} title={name}>{name}</button>
      {/if}
      <span class="subtitle">
        <span class="state" class:downloading role="img" aria-label={downloading ? m.download_start() : m.download_done()}>
          <ArrowDownToLine size={10} strokeWidth={3} />
        </span>
        {subtitle}
      </span>
    </span>
    {#if href}
      <button
        type="button"
        class="more"
        onclick={(event) => openMenu(event, () => menuOf(item))}
        aria-label={m.player_more()}
        title={m.player_more()}
        aria-haspopup="menu"
      >
        <Ellipsis size={18} />
      </button>
    {/if}
  </li>
{/snippet}

<div class="page">
  <header class="header">
    <div>
      <h1 class="page-title">{m.nav_downloads()}</h1>
      {#if totals && totals.songs > 0}
        <p class="page-subtitle">
          {m.downloads_counter({ songs: formatSongCount(totals.songs), size: formatBytes(totals.size) })}
        </p>
      {/if}
      {#if totals && totals.pending > 0}
        <p class="progress" class:waiting={waitReason}>
          {waitReason ?? m.downloads_pending({ count: totals.pending })}
          <button type="button" class="pause" onclick={togglePause}>
            {#if work?.paused}
              <ArrowDownToLine size={14} />
              {m.downloads_resume()}
            {:else}
              <Pause size={14} />
              {m.downloads_pause()}
            {/if}
          </button>
        </p>
      {/if}
      {#if usedShare !== null && totals && work?.freeBytes != null && !empty}
        <div class="storage">
          <div
            class="bar"
            role="meter"
            aria-label={m.settings_downloads_space()}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.round(usedShare * 100)}
          >
            <span class="used" style:width={`max(${usedShare * 100}%, 4px)`}></span>
          </div>
          <p class="legend">
            <span><span class="dot"></span>{m.downloads_used({ size: formatBytes(totals.size) })}</span>
            <span class:warning={work.lowSpace}>{m.downloads_free({ size: formatBytes(work.freeBytes) })}</span>
          </p>
        </div>
      {/if}
    </div>
    {#if songIds.length > 0}
      <div class="buttons">
        <button type="button" class="button button-primary" onclick={playAll}>
          <Play size={16} fill="currentColor" />
          {m.albums_play_all()}
        </button>
        <button type="button" class="button button-secondary" onclick={mix}>
          <MixIcon size={16} />
          {m.awesome_mix()}
        </button>
      </div>
    {/if}
  </header>

  {#if error}
    <p class="error">{error.message}</p>
  {/if}

  {#if empty}
    <p class="empty">{m.downloads_empty()}</p>
  {:else}
    <div class="filters" role="tablist" aria-label={m.downloads_filters()}>
      {#each FILTERS as option (option.id)}
        <button
          type="button"
          role="tab"
          class="filter"
          class:active={filter === option.id}
          aria-selected={filter === option.id}
          onclick={() => (filter = option.id)}
        >
          {option.label()}
        </button>
      {/each}
    </div>

    {#if filter === "songs"}
      {#if songRows.length > 0}
        <TrackList songs={songRows} kind="favorites" contextLabel={m.nav_downloads()} onerror={showError} />
      {:else}
        <p class="empty">{m.downloads_no_songs()}</p>
      {/if}
    {:else}
      <ul class="items">
        {#if favorites && filter === "all"}
          {@render row(favorites, hrefOf(favorites), m.nav_favorites(), status(favorites), "heart")}
        {/if}
        {#each collections as item (`${item.kind}:${item.itemId}`)}
          {@render row(item, hrefOf(item), item.name ?? m.downloads_unknown(), [item.subtitle, status(item)].filter(Boolean).join(" • "), null)}
        {/each}
        {#if looseSongs.length > 0 && filter === "all"}
          {@const all = looseSongs.reduce(
            (sum, item) => ({
              ...sum,
              songCount: sum.songCount + item.songCount,
              downloadedCount: sum.downloadedCount + item.downloadedCount,
              size: sum.size + item.size,
            }),
            { ...looseSongs[0], songCount: 0, downloadedCount: 0, size: 0 },
          )}
          {@render row(all, null, m.downloads_loose_songs(), status(all), "music")}
        {/if}
      </ul>
      {#if collections.length === 0 && filter !== "all"}
        <p class="empty">{m.downloads_nothing_here()}</p>
      {/if}
    {/if}
  {/if}
</div>

<style>
  .header {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-4);
  }

  .progress {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-3);
    margin-top: var(--space-1);
    color: var(--color-accent-text);
    font-size: var(--font-size-sm);
  }

  .progress.waiting {
    color: var(--color-text-muted);
  }

  .pause {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    padding: 2px var(--space-3);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--color-text);
    font: inherit;
    cursor: pointer;
  }

  .pause:hover {
    background: var(--color-surface-hover);
  }

  .storage {
    width: min(360px, 100%);
    margin-top: var(--space-3);
  }

  .bar {
    height: 6px;
    overflow: hidden;
    border-radius: var(--radius-pill);
    background: var(--color-surface-active);
  }

  .used {
    display: block;
    height: 100%;
    border-radius: var(--radius-pill);
    background: var(--color-accent);
  }

  .legend {
    display: flex;
    justify-content: space-between;
    gap: var(--space-3);
    margin-top: var(--space-1);
    color: var(--color-text-muted);
    font-size: var(--font-size-sm);
  }

  .legend .dot {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: var(--space-1);
    border-radius: var(--radius-pill);
    background: var(--color-accent);
  }

  .legend .warning {
    color: var(--color-error);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .buttons .button {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-4);
    font-size: 14px;
  }

  .filters {
    display: flex;
    gap: var(--space-2);
    margin: var(--space-5) 0 var(--space-4);
    overflow-x: auto;
    scrollbar-width: none;
  }

  .filter {
    flex: none;
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--color-text-muted);
    font-size: 14px;
    font-weight: var(--font-weight-medium);
    cursor: pointer;
  }

  .filter.active {
    border-color: transparent;
    background: var(--color-text);
    color: var(--color-text-inverse);
  }

  .items {
    display: flex;
    flex-direction: column;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .item {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2);
    border-radius: var(--radius-md);
  }

  .item:hover {
    background: var(--color-surface-hover);
  }

  .cover {
    flex: none;
    width: 56px;
    height: 56px;
  }

  .tile {
    width: 100%;
    height: 100%;
    display: grid;
    place-items: center;
    border-radius: var(--radius-sm);
    background: var(--color-surface);
    color: var(--color-text-muted);
  }

  .tile.favorites {
    background: var(--color-accent);
    color: var(--color-text);
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .name {
    overflow: hidden;
    padding: 0;
    border: none;
    background: none;
    color: var(--color-text);
    font: inherit;
    font-size: 15px;
    font-weight: var(--font-weight-medium);
    text-align: left;
    white-space: nowrap;
    text-overflow: ellipsis;
    text-decoration: none;
    cursor: pointer;
  }

  /* The whole line opens the item. */
  .name::after {
    content: "";
    position: absolute;
    inset: 0;
  }

  .item {
    position: relative;
  }

  .subtitle {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    overflow: hidden;
    color: var(--color-text-muted);
    font-size: var(--font-size-sm);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .state {
    flex: none;
    display: inline-grid;
    place-items: center;
    width: 14px;
    height: 14px;
    border-radius: var(--radius-pill);
    background: var(--color-accent);
    color: var(--color-text);
  }

  .state.downloading {
    background: var(--color-surface-active);
    color: var(--color-text-muted);
  }

  .more {
    position: relative;
    z-index: 1;
    width: 36px;
    height: 36px;
    display: grid;
    place-items: center;
    border: none;
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
  }

  .more:hover {
    color: var(--color-text);
  }

  .empty {
    margin-top: var(--space-6);
    color: var(--color-text-muted);
  }

  .error {
    margin-top: var(--space-3);
    color: var(--color-error);
    font-size: var(--font-size-sm);
  }
</style>
