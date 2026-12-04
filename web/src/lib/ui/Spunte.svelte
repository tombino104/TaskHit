<script lang="ts">
  import { t } from '../i18n';
  // Le spunte di materie o tipi di evento: spuntato = si vede. Togliendola si nasconde solo quella voce.
  import { app, scegliFiltri } from '../store.svelte';
  import { commuta } from '../events';

  let { quali }: { quali: 'materie' | 'tipi' } = $props();
  const voci = $derived<{ id: string; nome: string; colore?: string }[]>(quali === 'materie'
    ? (app.meta?.tags ?? []).map((m) => ({ id: m.id, nome: m.name, colore: m.color }))
    : (app.meta?.labels.filter((l) => !l.hidden) ?? []).map((l) => ({ id: l.id, nome: t(l.name) })));
  const cambia = (id: string) => scegliFiltri({ ...app.filtri, [quali]: commuta(app.filtri[quali], id) });
</script>

{#each voci as v (v.id)}
  <label>
    <input type="checkbox" checked={!app.filtri[quali].includes(v.id)} onchange={() => cambia(v.id)} />
    {#if v.colore}<i class="quadratino grande" style:background={v.colore}></i>{/if}
    <span>{v.nome}</span>
  </label>
{/each}

<style>
  label { display: flex; align-items: center; gap: 8px; min-width: 0; min-height: var(--riga, 44px); border-bottom: var(--bordo, 1px solid var(--filetto)); font-size: var(--misura, var(--t-b)); cursor: pointer; }
  input { flex: none; width: var(--casella, 18px); height: var(--casella, 18px); }
  span { min-width: 0; overflow-wrap: anywhere; hyphens: auto; }
</style>
