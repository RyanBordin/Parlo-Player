// Phone layout (spec 4.5): below ~700px wide the app uses bottom tabs and a
// phone Topbar instead of the sidebar. From 700px up, the desktop layout
// (spec 4.1 to 4.4) stays, which also serves tablets in landscape.
import Disc3 from "@lucide/svelte/icons/disc-3";
import Download from "@lucide/svelte/icons/download";
import Heart from "@lucide/svelte/icons/heart";
import House from "@lucide/svelte/icons/house";
import LibraryBig from "@lucide/svelte/icons/library-big";
import ListMusic from "@lucide/svelte/icons/list-music";
import MicVocal from "@lucide/svelte/icons/mic-vocal";
import Music from "@lucide/svelte/icons/music";
import Search from "@lucide/svelte/icons/search";
import { m } from "#lib/paraglide/messages.js";
import type { NavItem } from "#lib/shell/nav-items.ts";

const PHONE_QUERY = "(max-width: 699px)";
const DOWNLOADS_HREF = "/downloads";

const query = window.matchMedia(PHONE_QUERY);

export const layout = $state({ phone: query.matches });

query.addEventListener("change", (event) => {
  layout.phone = event.matches;
});

/** Library sections, as tabs at the top of their pages (spec 4.5). */
export const LIBRARY_TABS: NavItem[] = [
  { id: "songs", href: "/songs", label: m.nav_songs, icon: Music },
  { id: "albums", href: "/albums", label: m.nav_albums, icon: Disc3 },
  { id: "artists", href: "/artists", label: m.nav_artists, icon: MicVocal },
  { id: "playlists", href: "/playlists", label: m.playlists_label, icon: ListMusic },
  // The offline library (spec 4.5, 6.8): a second mode of the Library.
  { id: "downloads", href: DOWNLOADS_HREF, label: m.nav_downloads, icon: Download },
];

const LIBRARY_KEY = "parlo.library-tab";
/** The section of the normal library chosen last, for going back from the offline one. */
const NORMAL_LIBRARY_KEY = "parlo.library-normal-tab";

/** The Library tab opens the section chosen last time (spec 4.5). */
export function libraryHref(): string {
  try {
    const saved = localStorage.getItem(LIBRARY_KEY);
    if (LIBRARY_TABS.some((tab) => tab.href === saved)) return saved as string;
  } catch {
    // Storage unavailable: the first section.
  }
  return LIBRARY_TABS[0].href;
}

export function rememberLibraryTab(href: string) {
  try {
    localStorage.setItem(LIBRARY_KEY, href);
    if (href !== DOWNLOADS_HREF) localStorage.setItem(NORMAL_LIBRARY_KEY, href);
  } catch {
    // Not remembered this time.
  }
}

/** Whether the Library tab is in its offline mode (spec 4.5). */
export function isOfflineLibrary(): boolean {
  return libraryHref() === DOWNLOADS_HREF;
}

/**
 * Holding the Library tab switches between the normal and the offline
 * library (spec 4.5): the page the switch opens.
 */
export function otherLibraryHref(pathname: string): string {
  const offline = pathname === DOWNLOADS_HREF || (!libraryTabOf(pathname) && isOfflineLibrary());
  if (!offline) return DOWNLOADS_HREF;
  try {
    const saved = localStorage.getItem(NORMAL_LIBRARY_KEY);
    if (saved && saved !== DOWNLOADS_HREF && LIBRARY_TABS.some((tab) => tab.href === saved)) return saved;
  } catch {
    // Storage unavailable: the first section.
  }
  return LIBRARY_TABS[0].href;
}

/** The library section a page belongs to, if any (its sub-pages included). */
export function libraryTabOf(pathname: string): NavItem | undefined {
  return LIBRARY_TABS.find((tab) => pathname === tab.href || pathname.startsWith(`${tab.href}/`));
}

/** Exactly these 4 tabs, in this order (spec 4.5). */
export const PHONE_TABS: NavItem[] = [
  { id: "home", href: "/", label: m.nav_home, icon: House },
  { id: "search", href: "/search", label: m.nav_search, icon: Search },
  { id: "library", href: "/songs", label: m.nav_library, icon: LibraryBig },
  { id: "favorites", href: "/favorites", label: m.nav_favorites, icon: Heart },
];

/** The pages the tabs open: everything else is an inner page, with a back arrow. */
const TAB_PAGES = new Set(["/", "/search", "/favorites", "/songs", "/albums", "/artists", "/playlists", DOWNLOADS_HREF]);

export function isTabPage(pathname: string): boolean {
  return TAB_PAGES.has(pathname);
}

/** The tab a page belongs to: the library's sections and their sub-pages go to Library. */
export function activeTab(pathname: string): string {
  if (libraryTabOf(pathname)) return "library";
  if (pathname === "/search") return "search";
  if (pathname === "/favorites" || pathname.startsWith("/favorites/")) return "favorites";
  return "home";
}

/**
 * Song lines in the phone Now Playing drawer (Up next, Related): a third
 * bigger than the desktop's, for a finger. Font and icon sizes in pixels.
 */
export const PHONE_LIST = { scale: 4 / 3, title: 17, subtitle: 14, icon: 19 } as const;
