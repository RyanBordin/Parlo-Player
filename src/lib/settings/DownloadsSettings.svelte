<script lang="ts">
  // Settings > Downloads (spec 6.10): the quality of the offline downloads
  // (apart from streaming), "Wi-Fi only" on Android, the folder on desktop,
  // the space used and free, and "Remove all downloads".
  import { chooseDownloadsFolder, removeAllDownloads, type StreamQuality } from "#lib/api.ts";
  import { downloads, refreshDownloads } from "#lib/downloads.svelte.ts";
  import { describeError } from "#lib/errors.ts";
  import { formatBytes, formatSongCount } from "#lib/format.ts";
  import { m } from "#lib/paraglide/messages.js";
  import ActionSetting from "#lib/settings/ActionSetting.svelte";
  import { appSettings, updateSettings } from "#lib/settings/app-settings.svelte.ts";
  import ChoiceSetting from "#lib/settings/ChoiceSetting.svelte";
  import { IS_ANDROID } from "#lib/settings/registry.ts";
  import SettingRow from "#lib/settings/SettingRow.svelte";
  import SettingsGroup from "#lib/settings/SettingsGroup.svelte";
  import SwitchSetting from "#lib/settings/SwitchSetting.svelte";
  import { showToast } from "#lib/toasts.svelte.ts";

  const BIT_RATES = [320, 256, 192, 128];

  const modes: { value: StreamQuality["mode"]; label: string }[] = [
    { value: "original", label: m.settings_stream_original() },
    { value: "converted", label: m.settings_stream_converted() },
  ];
  const formats: { value: StreamQuality["format"]; label: string }[] = [
    { value: "opus", label: "Opus" },
    { value: "mp3", label: "MP3" },
  ];
  const bitRates = BIT_RATES.map((value) => ({ value, label: m.tracklist_kbps({ value }) }));

  let original = $derived(appSettings.download.mode === "original");
  let totals = $derived(downloads.totals);
  let status = $derived(downloads.status);
  /** A folder move is running: the buttons wait. */
  let moving = $state(false);

  $effect(() => {
    refreshDownloads().catch((e) => console.error("settings: could not read the downloads", e));
  });

  function change(download: Partial<StreamQuality>) {
    updateSettings({ download: { ...appSettings.download, ...download } });
  }

  async function chooseFolder(reset: boolean) {
    moving = true;
    try {
      const chosen = await chooseDownloadsFolder(reset);
      if (chosen) {
        downloads.status = chosen;
        // Kept by the backend; mirrored here so "Default folder" shows right.
        appSettings.downloadsFolder = reset ? null : chosen.folder;
        showToast(m.settings_downloads_folder_moved());
      }
    } catch (e) {
      showToast(describeError(e).message);
    } finally {
      moving = false;
    }
  }

  async function removeAll() {
    try {
      await removeAllDownloads();
      await refreshDownloads();
      showToast(m.settings_downloads_removed());
    } catch (e) {
      showToast(describeError(e).message);
    }
  }
</script>

<SettingsGroup title={m.settings_group_quality()} options={["download-quality", "download-format", "download-bit-rate"]}>
  <SettingRow option="download-quality">
    <ChoiceSetting value={appSettings.download.mode} choices={modes} onchange={(mode) => change({ mode })} />
  </SettingRow>
  <SettingRow option="download-format">
    <ChoiceSetting value={appSettings.download.format} choices={formats} disabled={original} onchange={(format) => change({ format })} />
  </SettingRow>
  <SettingRow option="download-bit-rate">
    <ChoiceSetting
      value={appSettings.download.maxBitRate}
      choices={bitRates}
      disabled={original}
      onchange={(maxBitRate) => change({ maxBitRate })}
    />
  </SettingRow>
</SettingsGroup>

{#if IS_ANDROID}
  <SettingsGroup title={m.settings_group_network()} options={["download-wifi-only"]}>
    <SettingRow option="download-wifi-only">
      <SwitchSetting checked={appSettings.downloadWifiOnly} onchange={(downloadWifiOnly) => updateSettings({ downloadWifiOnly })} />
    </SettingRow>
  </SettingsGroup>
{/if}

<SettingsGroup
  title={m.settings_group_storage()}
  options={[...(IS_ANDROID ? [] : ["downloads-folder"]), "downloads-space", "downloads-remove-all"]}
>
  {#if !IS_ANDROID}
    <SettingRow option="downloads-folder" stacked>
      <div class="folder">
        <code class="path" title={status?.folder}>{status?.folder ?? "–"}</code>
        <div class="buttons">
          <ActionSetting label={m.settings_downloads_folder_choose()} disabled={moving} onclick={() => chooseFolder(false)} />
          {#if appSettings.downloadsFolder}
            <ActionSetting label={m.settings_downloads_folder_default()} disabled={moving} onclick={() => chooseFolder(true)} />
          {/if}
        </div>
      </div>
    </SettingRow>
  {/if}
  <SettingRow option="downloads-space">
    <div class="space">
      <span>{totals ? m.downloads_counter({ songs: formatSongCount(totals.songs), size: formatBytes(totals.size) }) : "–"}</span>
      {#if status?.freeBytes != null}
        <span class="muted" class:warning={status.lowSpace}>{m.downloads_free({ size: formatBytes(status.freeBytes) })}</span>
      {/if}
    </div>
  </SettingRow>
  <SettingRow option="downloads-remove-all">
    <ActionSetting
      label={m.settings_downloads_remove_all_button()}
      disabled={!totals || (totals.songs === 0 && downloads.items.length === 0)}
      confirm={{ title: m.settings_downloads_remove_all_title(), message: m.settings_downloads_remove_all_confirm() }}
      onclick={removeAll}
    />
  </SettingRow>
</SettingsGroup>

<style>
  .folder {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-3);
  }

  .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-bg);
    color: var(--color-text-muted);
    font-size: var(--font-size-sm);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .buttons {
    display: flex;
    gap: var(--space-2);
  }

  .space {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: var(--space-1);
    font-size: 14px;
    font-weight: var(--font-weight-medium);
    text-align: right;
  }

  .muted {
    color: var(--color-text-muted);
    font-size: var(--font-size-sm);
    font-weight: normal;
  }

  .warning {
    color: var(--color-error);
  }
</style>
