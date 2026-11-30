<!--
  Le linee degli eventi di una settimana del mese: una riga sottile per evento, continua quando dura
  più giorni. Un evento di un giorno è la stessa linea, lunga una casella.
-->
<script lang="ts">
  import { app } from '../store.svelte';
  import { aCasa, colore, type Fascia } from '../events';

  let { linee, massimo = Infinity }: { linee: Fascia[]; massimo?: number } = $props();
  const visibili = $derived(linee.filter((f) => f.riga < massimo));
</script>

<div class="fasce" aria-hidden="true">
  {#each visibili as f (f.evento.id)}
    <span class="fascia" class:inizia={f.inizia} class:finisce={f.finisce}
      style="grid-column: {f.da + 1} / {f.a + 2}; grid-row: {f.riga + 1}"
      style:--giorni={f.a - f.da + 1}
      style:background={aCasa(app.meta, f.evento) ? 'var(--accento)' : colore(app.meta, f.evento.tag_id)}></span>
  {/each}
</div>

<style>
  .fasce { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); grid-auto-rows: 3px; row-gap: 2px; }
  /* Il margine in percentuale si riferisce alla larghezza della linea: diviso per i giorni vale sempre il 15% di una casella. */
  .fascia.inizia { margin-left: calc(15% / var(--giorni)); }
  .fascia.finisce { margin-right: calc(15% / var(--giorni)); }
</style>
