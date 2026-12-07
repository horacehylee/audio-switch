<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import {
    getState,
    setDefault,
    setPanelScreen,
    setSettings,
    toggleDefault,
    type AppState,
    type Screen,
    type Settings,
  } from './lib/backend';

  let state = $state<AppState | null>(null);
  let screen = $state<Screen>('status');
  let form = $state<Settings | null>(null);
  let capturing = $state(false);
  let unlisteners: Array<() => void> = [];

  const current = $derived(state?.devices.find((d) => d.isDefault) ?? null);
  const pinnedRows = $derived.by(() => {
    if (!state) return [];
    return state.settings.devices.map((id) => {
      const device = state!.devices.find((d) => d.id === id);
      return { id, device, missing: !device };
    });
  });
  const other = $derived.by(() => {
    if (!state || !current) return null;
    const otherId = state.settings.devices.find((id) => id !== current.id);
    return state.devices.find((d) => d.id === otherId) ?? null;
  });

  onMount(() => {
    listen<AppState>('device-changed', (event) => {
      state = event.payload;
    }).then((u) => unlisteners.push(u));
    getState().then(apply).catch(console.error);
    listen('panel-shown', () => {
      screen = 'status';
    }).then((u) => unlisteners.push(u));
    return () => unlisteners.forEach((u) => u());
  });

  function apply(next: AppState) {
    state = next;
    form ??= { ...next.settings, devices: [...next.settings.devices] as [string, string] };
  }

  function showScreen(next: Screen) {
    screen = next;
    setPanelScreen(next).catch(console.error);
  }

  function captureKeydown(event: KeyboardEvent) {
    if (!capturing || !form) return;
    event.preventDefault();
    event.stopPropagation();
    const key = event.code;
    const modifiers = ['ControlLeft', 'ControlRight', 'AltLeft', 'AltRight', 'ShiftLeft', 'ShiftRight', 'MetaLeft', 'MetaRight'];
    if (modifiers.includes(key)) return; // wait for a real key
    const mods: string[] = [];
    if (event.ctrlKey) mods.push('Ctrl');
    if (event.altKey) mods.push('Alt');
    if (event.shiftKey) mods.push('Shift');
    if (event.metaKey) mods.push('Win');
    form = { ...form, hotkey: [...mods, key].join('+') };
    capturing = false;
  }

  async function save() {
    if (!form) return;
    try {
      apply(await setSettings(form));
      showScreen('status');
    } catch (error) {
      console.error('save failed', error);
    }
  }

  function keyParts(hotkey: string): string[] {
    return hotkey.split('+').map(prettyPart);
  }

  function prettyPart(part: string): string {
    if (part === 'Ctrl' || part === 'Alt' || part === 'Shift' || part === 'Win') return part;
    if (part.startsWith('Key')) return part.slice(3);
    if (part.startsWith('Digit')) return part.slice(5);
    const spaced = part.replace(/([a-z])([A-Z])/g, '$1 $2');
    return spaced.charAt(0).toUpperCase() + spaced.slice(1);
  }

  function isHeadphones(name: string): boolean {
    return /head(set|phone|band)|ear(phone|bud)/i.test(name);
  }

  function shortName(name: string): string {
    return name.replace(/\s*\([^)]*\)\s*$/, '').trim() || name;
  }
</script>

{#snippet SpeakerIcon()}
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <rect x="4" y="2.5" width="16" height="19" rx="3" />
    <circle cx="12" cy="14.5" r="3.2" />
    <circle cx="12" cy="6.8" r="1.4" fill="currentColor" stroke="none" />
  </svg>
{/snippet}

{#snippet HeadphonesIcon()}
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4 14v-2a8 8 0 0 1 16 0v2" />
    <rect x="3" y="14" width="4" height="6" rx="1.6" />
    <rect x="17" y="14" width="4" height="6" rx="1.6" />
  </svg>
{/snippet}

{#snippet SwapIcon()}
  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
    <path d="M16 3l4 4-4 4" /><path d="M20 7H7" />
    <path d="M8 21l-4-4 4-4" /><path d="M4 17h13" />
  </svg>
{/snippet}

{#snippet GearIcon()}
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" /></svg>
{/snippet}

{#snippet BackIcon()}
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 18l-6-6 6-6" /></svg>
{/snippet}

<svelte:window on:keydown={captureKeydown} />

{#if state}
  {#if screen === 'settings' && form}
    <main class="panel">
      <header>
        <button class="icon-btn" aria-label="Back" onclick={() => showScreen('status')}>
          <BackIcon />
        </button>
        <h3>Settings</h3>
      </header>
      <div class="card">
        <div class="row">
          <label for="hotkey">Toggle hotkey</label>
          <button
            id="hotkey"
            class="capture"
            class:capturing
            title="Click, then press the key combination"
            onclick={() => (capturing = true)}
          >
            {#if capturing}
              <span class="capture-hint">Press keys…</span>
            {:else}
              {#each keyParts(form.hotkey) as part (part)}<kbd>{part}</kbd>{/each}
            {/if}
          </button>
        </div>
      </div>
      <div class="card">
        {#each [0, 1] as slot (slot)}
          <div class="row">
            <label for={'device-' + slot}>{slot === 0 ? 'Swap A' : 'Swap B'}</label>
            <select id={'device-' + slot} bind:value={form.devices[slot]}>
              {#each state.devices as device (device.id)}
                <option value={device.id}>{device.name}</option>
              {/each}
            </select>
          </div>
        {/each}
      </div>
      <div class="card">
        <div class="row">
          <label for="autostart">Launch at startup</label>
          <input id="autostart" type="checkbox" bind:checked={form.autostart} />
        </div>
      </div>
      <button class="btn primary block" onclick={save}>Save changes</button>
      <p class="note">Changes apply immediately.</p>
    </main>
  {:else}
    <main class="panel">
      <header>
        <h3>Audio Switch</h3>
        <span class="spacer"></span>
        <button class="icon-btn" aria-label="Settings" onclick={() => showScreen('settings')}>
          <GearIcon />
        </button>
      </header>
      <div class="label">Default output</div>
      <div class="hero">
        <span class="hero-glyph">
          {#if current && isHeadphones(current.name)}<HeadphonesIcon />{:else}<SpeakerIcon />{/if}
        </span>
        <div class="hero-text">
          <div class="hero-name">{current?.name ?? 'No output device'}</div>
          <div class="hero-sub">
            Switch with
            {#each keyParts(state.settings.hotkey) as part (part)}<kbd>{part}</kbd>{/each}
          </div>
        </div>
      </div>
      <div class="card">
        {#each pinnedRows as row, i (row.id)}
          {#if row.device}
            <button
              class="dev-row"
              class:active={row.device.isDefault}
              onclick={() => setDefault(row.device!.id).then(apply).catch(console.error)}
            >
              <span class="dev-glyph">
                {#if isHeadphones(row.device.name)}<HeadphonesIcon />{:else}<SpeakerIcon />{/if}
              </span>
              <span class="dev-name">{row.device.name}</span>
              {#if row.device.isDefault}<span class="badge">Default</span>{/if}
              {#if i === 0 && !row.device.isDefault}<span class="swap-hint">Swap</span>{/if}
            </button>
          {:else}
            <div class="dev-row missing">
              <span class="dev-glyph"><SpeakerIcon /></span>
              <span class="dev-name">Device unplugged</span>
            </div>
          {/if}
        {/each}
      </div>
      <button
        class="btn primary block"
        disabled={!other}
        onclick={() => toggleDefault().then(apply).catch(console.error)}
      >
        <SwapIcon />
        {other ? `Swap to ${shortName(other.name)}` : 'No second device pinned'}
      </button>
    </main>
  {/if}
{/if}

<style>
  main {
    height: 100%;
    padding: 14px;
    display: flex;
    flex-direction: column;
  }

  header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
  }

  h3 {
    font-size: 14px;
    font-weight: 600;
  }

  .spacer {
    flex: 1;
  }

  .icon-btn {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }

  .icon-btn:hover {
    background: var(--card);
    color: var(--ink);
  }

  .label {
    font-size: 12px;
    color: var(--muted);
  }

  .hero {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 4px 0 12px;
  }

  .hero-glyph {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--accent) 16%, var(--tray));
    color: var(--accent);
    flex: none;
  }

  .hero-glyph svg {
    width: 18px;
    height: 18px;
  }

  .hero-text {
    min-width: 0;
  }

  .hero-name {
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.01em;
    line-height: 1.2;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 246px;
  }

  .hero-sub {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--muted);
    margin-top: 3px;
  }

  kbd {
    display: inline-block;
    padding: 1px 6px;
    border: 1px solid var(--line);
    border-radius: 5px;
    background: var(--tray);
    font-family: inherit;
    font-size: 11px;
    line-height: 1.5;
    color: var(--ink);
  }

  .card {
    background: var(--card);
    border-radius: 12px;
    padding: 6px 10px;
    margin-bottom: 10px;
  }

  .card .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    min-height: 40px;
  }

  .card .row + .row {
    border-top: 1px solid var(--line);
  }

  label {
    font-size: 13px;
  }

  .capture {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-width: 104px;
    justify-content: center;
    padding: 5px 10px;
    border: 1px dashed var(--line);
    border-radius: 7px;
    background: var(--tray);
    color: var(--ink);
    cursor: pointer;
  }

  .capture:hover {
    border-color: color-mix(in srgb, var(--accent) 60%, var(--line));
  }

  .capture.capturing {
    border-style: solid;
    border-color: var(--accent);
  }

  .capture-hint {
    font-size: 12px;
    color: var(--muted);
  }

  select {
    color: var(--ink);
    background: var(--tray);
    border: 1px solid var(--line);
    border-radius: 6px;
    padding: 5px 8px;
    max-width: 170px;
  }

  input[type='checkbox'] {
    accent-color: var(--accent);
    width: 16px;
    height: 16px;
  }

  .dev-row {
    display: flex;
    align-items: center;
    gap: 8px;
    width: calc(100% + 8px);
    margin: 0 -4px;
    padding: 7px 8px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--ink);
    text-align: left;
    cursor: pointer;
    font-size: 13px;
  }

  .dev-row + .dev-row {
    margin-top: 2px;
  }

  .dev-row:hover {
    background: var(--button-hover);
  }

  .dev-row.active,
  .dev-row.missing {
    cursor: default;
  }

  .dev-row.active:hover {
    background: transparent;
  }

  .dev-row.missing {
    color: var(--tertiary);
  }

  .dev-glyph {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 7px;
    background: var(--tray);
    color: var(--muted);
    flex: none;
  }

  .dev-row.active .dev-glyph {
    color: var(--accent);
  }

  .dev-name {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .badge {
    font-size: 11px;
    font-weight: 600;
    color: var(--accent);
  }

  .swap-hint {
    font-size: 11px;
    color: var(--muted);
    opacity: 0;
    transition: opacity 120ms ease;
  }

  .dev-row:not(.active):hover .swap-hint {
    opacity: 1;
  }

  @media (prefers-reduced-motion: reduce) {
    .swap-hint {
      transition: none;
    }
  }

  .btn {
    display: inline-flex;
    justify-content: center;
    align-items: center;
    gap: 8px;
    padding: 9px 14px;
    border: 0;
    border-radius: 8px;
    font-weight: 600;
    cursor: pointer;
  }

  .btn.primary {
    background: var(--accent);
    color: #fff;
  }

  .btn.primary:hover:enabled {
    filter: brightness(1.08);
  }

  .btn.primary:disabled {
    background: var(--card);
    color: var(--tertiary);
    cursor: default;
    font-weight: 400;
  }

  .btn.block {
    width: 100%;
  }

  main > .btn.block {
    margin-top: auto;
  }

  .note {
    font-size: 12px;
    color: var(--tertiary);
    margin: 10px 2px 0;
  }
</style>
