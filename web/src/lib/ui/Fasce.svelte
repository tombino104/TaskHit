<!-- Le linee degli eventi lunghi su una settimana di sette colonne. -->
<script lang="ts">
  import { app } from '../store.svelte';
  import { aCasa, materiaDi, periodo, type Fascia } from '../events';

  let { linee, massimo = Infinity, collegate = false }: { linee: Fascia[]; massimo?: number; collegate?: boolean } = $props();
  const visibili = $derived(linee.filter((f) => f.riga < massimo));
</script>

<div class="fasce" aria-hidden={collegate ? undefined : 'true'}>
  {#each visibili as f (f.evento.id)}
    <svelte:element this={collegate ? 'a' : 'span'} href={collegate ? `#/evento/${f.evento.id}` : undefined}
      title={collegate ? [f.evento.title, periodo(f.evento)].filter(Boolean).join(' · ') : undefined}
      class="fascia" class:casa={aCasa(app.meta, f.evento)} class:inizia={f.inizia} class:finisce={f.finisce}
      style="grid-column: {f.da + 1} / {f.a + 2}; grid-row: {f.riga + 1}"
      style:--materia={materiaDi(app.meta, f.evento.tag_id)?.color}>
      <span>{f.evento.title}</span>
    </svelte:element>
  {/each}
</div>

<style>
  .fasce { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); grid-auto-rows: 14px; row-gap: 2px; }
  /* Gli angoli tondi e lo stacco dal bordo segnano dove l'evento inizia e finisce davvero. */
  .fascia { min-width: 0; display: flex; align-items: center; padding: 0 5px; font-size: 10px; line-height: 14px;
    background: color-mix(in srgb, var(--materia, var(--attenuato)) 30%, var(--sfondo)); color: var(--inchiostro); }
  .fascia.casa { background: color-mix(in srgb, var(--accento) 32%, var(--sfondo)); }
  .fascia.inizia { margin-left: 3px; border-left: 3px solid var(--materia, var(--attenuato)); border-radius: 7px 0 0 7px; }
  .fascia.casa.inizia { border-left-color: var(--accento); }
  .fascia.finisce { margin-right: 3px; border-top-right-radius: 7px; border-bottom-right-radius: 7px; }
  .fascia span { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  a.fascia:focus-visible { outline: 2px solid var(--accento); outline-offset: -2px; }
</style>
