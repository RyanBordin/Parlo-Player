<script lang="ts">
  // Home (spec 6.1): six sections, in the order and with the visibility set
  // in Settings > Appearance (spec 6.10). Song sections have "Play all";
  // album and artist rows have "See more".
  import type { Snippet } from "svelte";
  import { playContext, type SongRow } from "#lib/api.ts";
  import AlbumCard from "#lib/components/cards/AlbumCard.svelte";
  import ArtistCard from "#lib/components/cards/ArtistCard.svelte";
  import Carousel from "#lib/components/cards/Carousel.svelte";
  import PlayAllButton from "#lib/components/cards/PlayAllButton.svelte";
  import TrackCard from "#lib/components/cards/TrackCard.svelte";
  import TrackShelf from "#lib/components/cards/TrackShelf.svelte";
  import WifiOff from "@lucide/svelte/icons/wifi-off";
  import { connection } from "#lib/connection.svelte.ts";
  import { describeError } from "#lib/errors.ts";
  import PullToRefresh from "#lib/components/PullToRefresh.svelte";
  import { home, homeLayout, refreshHome, type HomeRowId } from "#lib/home.svelte.ts";
  import { m } from "#lib/paraglide/messages.js";
  import { layout } from "#lib/shell/phone.svelte.ts";
  import { startLightSync, syncState } from "#lib/sync.svelte.ts";

  /** Cover width of the standard and the large ("Listen again") cards;
   * a bit smaller on the phone (spec 4.5). */
  let CARD = $derived(layout.phone ? 140 : 160);
  let LARGE_CARD = $derived(layout.phone ? 160 : 200);

  // The last data shows at once; then each opening and each sync refresh it.
  $effect(() => {
    void syncState.finishedCount;
    refreshHome();
  });

  function showError(e: unknown) {
    home.error = describeError(e);
  }

  /** Pull to refresh (spec 4.5): the rows, and what changed on the server. */
  function pullRefresh() {
    startLightSync();
    return refreshHome();
  }

  /** A song section plays its whole list, from `index` ("Playing from" its title). */
  function playRow(row: SongRow | undefined, index: number, label: string) {
    if (row) playContext(row.allIds, index, label).catch(showError);
  }

  const ROWS: Record<HomeRowId, Snippet> = {
    "listen-again": listenAgain,
    "favorite-songs": favoriteSongs,
    "most-played-albums": mostPlayedAlbums,
    "favorite-albums": favoriteAlbums,
    "forgotten-favorites": forgottenFavorites,
    "favorite-artists": favoriteArtists,
  };

  let rows = $derived(homeLayout().filter((row) => row.visible));
</script>

{#snippet seeMore(href: string)}
  <a class="pill" {href}>{m.home_see_more()}</a>
{/snippet}

{#if layout.phone}
  <PullToRefresh onrefresh={pullRefresh} />
{/if}

<div class="page">
  <h1 class="page-title">{m.nav_home()}</h1>
  {#if connection.offline}
    <!-- Spec 10.4: the Home depends on the server; offline, the downloads instead. -->
    <section class="offline">
      <WifiOff size={32} />
      <h2>{m.home_offline_title()}</h2>
      <p>{m.home_offline_text()}</p>
      <a class="button button-primary" href="/downloads">{m.offline_go_to_downloads()}</a>
    </section>
  {:else}
    {#if home.error}
      <p class="error">{home.error.message}</p>
    {/if}

    <div class="rows">
      {#each rows as row (row.id)}
        {@render ROWS[row.id]()}
      {/each}
    </div>
  {/if}
</div>

{#snippet listenAgain()}
  <Carousel
    title={m.home_listen_again()}
    count={home.library?.listenAgain.songs.length ?? 0}
    loaded={home.library !== null}
    empty={m.home_listen_again_empty()}
  >
    {#snippet actions()}
      <PlayAllButton onplay={() => playRow(home.library?.listenAgain, 0, m.home_listen_again())} />
    {/snippet}
    {#each home.library?.listenAgain.songs ?? [] as song, index (song.id)}
      <TrackCard
        {song}
        size={LARGE_CARD}
        large
        contextLabel={m.home_listen_again()}
        onplay={() => playRow(home.library?.listenAgain, index, m.home_listen_again())}
      />
    {/each}
  </Carousel>
{/snippet}

{#snippet favoriteSongs()}
  <TrackShelf
    title={m.home_starred_songs()}
    row={home.library?.starredSongs ?? null}
    loaded={home.library !== null}
    empty={m.home_starred_songs_empty()}
    onerror={showError}
  />
{/snippet}

{#snippet mostPlayedAlbums()}
  <Carousel
    title={m.home_most_played_albums()}
    count={home.activity?.mostPlayedAlbums.length ?? 0}
    loaded={home.activity !== null}
    empty={m.home_most_played_albums_empty()}
  >
    {#snippet actions()}{@render seeMore("/home/most-played-albums")}{/snippet}
    {#each home.activity?.mostPlayedAlbums ?? [] as album (album.id)}
      <AlbumCard {album} size={CARD} onerror={showError} />
    {/each}
  </Carousel>
{/snippet}

{#snippet favoriteAlbums()}
  <Carousel
    title={m.home_starred_albums()}
    count={home.library?.starredAlbums.length ?? 0}
    loaded={home.library !== null}
    empty={m.home_starred_albums_empty()}
  >
    {#snippet actions()}{@render seeMore("/home/favorite-albums")}{/snippet}
    {#each home.library?.starredAlbums ?? [] as album (album.id)}
      <AlbumCard {album} size={CARD} onerror={showError} />
    {/each}
  </Carousel>
{/snippet}

{#snippet forgottenFavorites()}
  <TrackShelf
    title={m.home_forgotten_starred()}
    row={home.library?.forgottenStarred ?? null}
    loaded={home.library !== null}
    empty={m.home_forgotten_starred_empty()}
    onerror={showError}
  />
{/snippet}

{#snippet favoriteArtists()}
  <Carousel
    title={m.home_starred_artists()}
    count={home.library?.starredArtists.length ?? 0}
    loaded={home.library !== null}
    empty={m.home_starred_artists_empty()}
  >
    {#snippet actions()}{@render seeMore("/home/favorite-artists")}{/snippet}
    {#each home.library?.starredArtists ?? [] as artist (artist.id)}
      <ArtistCard {artist} size={CARD} />
    {/each}
  </Carousel>
{/snippet}

<style>
  .offline {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-3);
    max-width: 420px;
    margin: 48px auto 0;
    padding: var(--space-6) var(--space-5);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-lg);
    background: var(--color-surface);
    color: var(--color-text-muted);
    text-align: center;
  }

  .offline h2 {
    margin: 0;
    color: var(--color-text);
    font-size: var(--font-size-lg);
  }

  .offline p {
    margin: 0;
    font-size: 14px;
  }

  .offline .button {
    margin-top: var(--space-2);
    padding: var(--space-2) var(--space-5);
    text-decoration: none;
  }

  .rows {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    margin-top: var(--space-6);
  }

  .error {
    margin-top: var(--space-3);
    color: var(--color-error);
    font-size: var(--font-size-sm);
  }
</style>
