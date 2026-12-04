<!--
  Le linee degli eventi di una settimana del mese: una riga sottile per evento, continua quando dura
  più giorni. Un evento di un giorno è la stessa linea, lunga una casella.
-->
<script lang="ts">
  import { app } from '../store.svelte';
  import { aCasa, colore, tratto, type Fascia } from '../events';

  /** `solo` mette in risalto una materia e spegne le altre: si riconosce anche senza distinguere i colori. */
  let { linee, massimo = Infinity, solo = null }: { linee: Fascia[]; massimo?: number; solo?: string | null } = $props();
  const visibili = $derived(linee.filter((f) => f.riga < massimo));
</script>

<div class="fasce" aria-hidden="true">
  {#each visibili as f (f.evento.id)}
    <span class="fascia" class:inizia={f.inizia} class:finisce={f.finisce} class:programmato={!!f.evento.publish_at} class:in-attesa={!!f.evento.attesa}
      class:spenta={!!solo && (aCasa(app.meta, f.evento) || f.evento.tag_id !== solo)}
      style="grid-column: {f.da + 1} / {f.a + 2}; grid-row: {f.riga + 1}"
      style:--giorni={f.a - f.da + 1}
      style:background={aCasa(app.meta, f.evento) ? 'var(--accento)' : tratto(colore(app.meta, f.evento.tag_id))}></span>
  {/each}
</div>

<style>
  .fasce { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); grid-auto-rows: 3px; row-gap: 2px; }
  /* Il margine in percentuale si riferisce alla larghezza della linea: diviso per i giorni vale sempre il 15% di una casella. */
  .fascia.spenta { opacity: .12; }
  .fascia.inizia { margin-left: calc(15% / var(--giorni)); }
  .fascia.finisce { margin-right: calc(15% / var(--giorni)); }
  /* Una linea spezzata per ciò che la classe non vede ancora: punti se deve partire, tratti se è programmato. */
  .fascia.in-attesa { -webkit-mask-image: repeating-linear-gradient(90deg, #000 0 3px, transparent 3px 5px); mask-image: repeating-linear-gradient(90deg, #000 0 3px, transparent 3px 5px); }
  .fascia.programmato { -webkit-mask-image: repeating-linear-gradient(90deg, #000 0 6px, transparent 6px 9px); mask-image: repeating-linear-gradient(90deg, #000 0 6px, transparent 6px 9px); }
</style>
