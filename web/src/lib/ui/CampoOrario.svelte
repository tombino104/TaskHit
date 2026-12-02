<script lang="ts">
  import { t } from '../i18n';
  // Ora della pubblicazione, con i minuti di cinque in cinque. Due menu e non il selettore del dispositivo,
  // che su iPhone mostra comunque tutti i minuti.
  import { minutiScelta } from '../dates';

  let { etichetta, valore = $bindable() }: { etichetta: string; valore: string } = $props();

  const due = (n: number) => String(n).padStart(2, '0');
  const ORE = Array.from({ length: 24 }, (_, i) => due(i));
  const ore = $derived(valore.slice(0, 2));
  const minuti = $derived(valore.slice(3, 5));
</script>

<div role="group" aria-label={etichetta}>
  <span class="dato" aria-hidden="true">{etichetta}</span>
  <span class="valore mono">
    <select aria-label={t('Ora di pubblicazione')} value={ore} onchange={(e) => (valore = `${e.currentTarget.value}:${minuti}`)}>
      {#each ORE as h (h)}<option value={h}>{h}</option>{/each}
    </select>
    <span aria-hidden="true">:</span>
    <select aria-label={t('Minuti di pubblicazione')} value={minuti} onchange={(e) => (valore = `${ore}:${e.currentTarget.value}`)}>
      {#each minutiScelta(minuti) as m (m)}<option value={m}>{m}</option>{/each}
    </select>
  </span>
</div>

<style>
  div { display: flex; flex-direction: column; gap: 2px; border-bottom: 1px solid var(--inchiostro); padding: 0 0 8px; min-height: 52px; }
  .valore { display: flex; align-items: center; gap: 4px; font-size: 16px; }
  select { appearance: none; -webkit-appearance: none; min-width: 48px; min-height: 32px; padding: 0 10px; border: 1px solid var(--filetto); border-radius: 0; background: var(--superficie); text-align: center; text-align-last: center; cursor: pointer; }
</style>
