<script lang="ts">
  // Phone tabs (spec 4.5): exactly Home, Search, Library and Favorites, in
  // place of the sidebar. Tapping the tab already open starts it over: from
  // an inner page (an artist, an album, "See more") it opens the tab's own
  // page; on that page it goes back to the top. Holding Library switches
  // between the normal and the offline library (spec 4.5).
  import Download from "@lucide/svelte/icons/download";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { m } from "#lib/paraglide/messages.js";
  import { activeTab, isOfflineLibrary, isTabPage, libraryHref, otherLibraryHref, PHONE_TABS } from "#lib/shell/phone.svelte.ts";

  /** How long a press lasts before it counts as holding. */
  const HOLD_MS = 500;

  let { onReselect }: { onReselect: () => void } = $props();

  let active = $derived(activeTab(page.url.pathname));
  /** Read again on each navigation, since the mode is kept in storage. */
  let offline = $derived.by(() => {
    void page.url.pathname;
    return isOfflineLibrary();
  });

  let holdTimer: ReturnType<typeof setTimeout> | undefined;
  /** The press became a hold: the click that follows does nothing. */
  let held = false;

  function onclick(event: MouseEvent, id: string) {
    if (held) {
      held = false;
      event.preventDefault();
      return;
    }
    // Another tab, or an inner page of this one: the link opens the tab's page.
    if (id !== active || !isTabPage(page.url.pathname)) return;
    event.preventDefault();
    onReselect();
  }

  function onpointerdown(id: string) {
    if (id !== "library") return;
    held = false;
    clearTimeout(holdTimer);
    holdTimer = setTimeout(() => {
      held = true;
      navigator.vibrate?.(15);
      goto(otherLibraryHref(page.url.pathname));
    }, HOLD_MS);
  }

  function cancelHold() {
    clearTimeout(holdTimer);
  }
</script>

<nav class="tabs" aria-label={m.nav_label()}>
  {#each PHONE_TABS as tab (tab.id)}
    {@const current = tab.id === active}
    <a
      href={tab.id === "library" ? libraryHref() : tab.href}
      class:active={current}
      aria-current={current ? "page" : undefined}
      onclick={(event) => onclick(event, tab.id)}
      onpointerdown={() => onpointerdown(tab.id)}
      onpointerup={cancelHold}
      onpointercancel={cancelHold}
      onpointerleave={cancelHold}
      oncontextmenu={(event) => tab.id === "library" && event.preventDefault()}
    >
      <span class="pill">
        {#if tab.id === "library" && offline}<Download />{:else}<tab.icon />{/if}
      </span>
      <span class="label">{tab.label()}</span>
    </a>
  {/each}
</nav>

<style>
  .tabs {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    padding: var(--space-2) var(--space-2) var(--space-3);
    border-top: 1px solid var(--color-border);
    background: var(--color-bg);
  }

  a {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
    color: var(--color-text-muted);
    font-size: var(--font-size-xs);
    font-weight: var(--font-weight-medium);
    text-decoration: none;
    -webkit-tap-highlight-color: transparent;
  }

  .pill {
    display: grid;
    place-items: center;
    width: 56px;
    height: 30px;
    border-radius: var(--radius-pill);
    transition: background-color var(--transition-fast);
  }

  /* Spec 4.5: the active tab looks like the sidebar's active item (spec 4.2):
     dark grey pill, icon and text bright white. */
  a.active {
    color: var(--color-text);
  }

  a.active .pill {
    background: var(--color-surface-active);
  }
</style>
