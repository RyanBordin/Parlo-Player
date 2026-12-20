<script lang="ts">
  // Offline mode (spec 10.4): a discreet line at the top while the server
  // cannot be reached. It goes away by itself when the server answers.
  import WifiOff from "@lucide/svelte/icons/wifi-off";
  import { m } from "#lib/paraglide/messages.js";
</script>

<div class="banner" role="status">
  <WifiOff size={14} />
  <span>{m.offline_banner()}</span>
  <a href="/downloads">{m.offline_go_to_downloads()}</a>
</div>

<style>
  .banner {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-4);
    border-bottom: 1px solid var(--color-border);
    background: var(--color-surface);
    color: var(--color-text-muted);
    font-size: var(--font-size-sm);
  }

  a {
    color: var(--color-accent-text);
    font-weight: var(--font-weight-medium);
    text-decoration: none;
  }

  a:hover {
    text-decoration: underline;
  }
</style>
