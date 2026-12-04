<script lang="ts">
  import { t } from '../i18n';
  // Un'ora con i minuti di cinque in cinque. Due menu e non il selettore del dispositivo,
  // che su iPhone mostra comunque tutti i minuti.
  import { minutiScelta } from '../dates';

  let { etichetta, valore = $bindable(), facoltativo = false, disabled = false, onchange }: {
    etichetta: string; valore: string; facoltativo?: boolean; disabled?: boolean; onchange?: (valore: string) => void;
  } = $props();

  const due = (n: number) => String(n).padStart(2, '0');
  const ORE = Array.from({ length: 24 }, (_, i) => due(i));
  const ore = $derived(valore.slice(0, 2));
  const minuti = $derived(valore.slice(3, 5));

  /** Senza ora il campo resta vuoto; scegliendone una i minuti partono da zero. */
  function scegli(h: string, m: string) {
    valore = h ? `${h}:${m || '00'}` : '';
    onchange?.(valore);
  }
</script>

<div role="group" aria-label={facoltativo ? `${etichetta} ${t('· facoltativo')}` : etichetta}>
  <span class="dato" aria-hidden="true">{etichetta}{#if facoltativo} <span class="facolt">{t('· facoltativo')}</span>{/if}</span>
  <span class="valore mono">
    <select aria-label={t('{campo}: ore', { campo: etichetta })} value={ore} {disabled} onchange={(e) => scegli(e.currentTarget.value, minuti)}>
      {#if facoltativo}<option value="">—</option>{/if}
      {#each ORE as h (h)}<option value={h}>{h}</option>{/each}
    </select>
    <span aria-hidden="true">:</span>
    <select aria-label={t('{campo}: minuti', { campo: etichetta })} value={minuti} disabled={disabled || !ore} onchange={(e) => scegli(ore, e.currentTarget.value)}>
      {#if !ore}<option value="">—</option>{:else}{#each minutiScelta(minuti) as m (m)}<option value={m}>{m}</option>{/each}{/if}
    </select>
  </span>
</div>

<style>
  div { display: flex; flex-direction: column; gap: 2px; border-bottom: 1px solid var(--inchiostro); padding: 0 0 8px; min-height: 52px; }
  .facolt { margin-left: 4px; text-transform: none; letter-spacing: 0; color: var(--attenuato); }
  .valore { display: flex; align-items: center; gap: 4px; font-size: var(--t-l); }
  select { appearance: none; -webkit-appearance: none; min-width: 48px; min-height: 40px; padding: 0 10px; border: 1px solid var(--filetto); border-radius: 0; background: var(--superficie); text-align: center; text-align-last: center; cursor: pointer; }
</style>
