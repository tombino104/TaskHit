<script lang="ts">
  import { curva, fascia } from '../curva';
  import { t } from '../i18n';
  // Un punto per giorno, uniti da una curva, oppure un blocco per giorno: ognuno sceglie per sé (#79).
  // In entrambi i casi dal basso: pubblici (accento), privati (attenuato) e corsi, ognuno col colore del tema.
  export interface Colonna { etichetta: string; nome: string; pubblici: number; privati: number; corsi: number; oggi?: boolean }
  let { colonne, periodo, altezza = 180, assi = true, strette = false, blocchi = false }: {
    colonne: Colonna[]; periodo: string; altezza?: number; assi?: boolean; strette?: boolean; blocchi?: boolean;
  } = $props();

  const pubblici = $derived(colonne.map((c) => c.pubblici));
  const senzaCorsi = $derived(colonne.map((c) => c.pubblici + c.privati));
  const totali = $derived(colonne.map((c) => c.pubblici + c.privati + c.corsi));
  const unita = $derived(altezza / Math.max(3, ...totali));
  const zeri = $derived(colonne.map(() => 0));
  const descrizione = $derived(
    `${t('Eventi per giorno, {periodo}', { periodo: periodo.toLowerCase() })}: ${colonne.flatMap((c, i) => (totali[i] ? [`${c.nome} ${totali[i]}`] : [])).join(', ') || t('nessuno')}`,
  );
  /** Il centro della colonna `i`, in percentuale. */
  const centro = (i: number) => `${((i + 0.5) / colonne.length) * 100}%`;
</script>

<div role="img" aria-label={descrizione} class="grafico" class:strette class:blocchi>
  <div class="piano" style:height="{altezza}px" aria-hidden="true">
    {#if blocchi}
      <div class="colonne">
        {#each colonne as c, i (i)}
          <div class="colonna">
            <div class="pila">
              <i class="pub" style:height="{c.pubblici * unita}px"></i>
              <i class="priv" style:height="{c.privati * unita}px"></i>
              <i class="cor" style:height="{c.corsi * unita}px"></i>
            </div>
          </div>
        {/each}
      </div>
    {:else}
      {#each colonne as _, i (i)}<i class="linea" style:left={centro(i)}></i>{/each}
      <svg viewBox="0 0 {Math.max(1, colonne.length)} {altezza}" preserveAspectRatio="none">
        <path class="pub" d={fascia(zeri, pubblici, unita, altezza)} />
        <path class="priv" d={fascia(pubblici, senzaCorsi, unita, altezza)} />
        <path class="cor" d={fascia(senzaCorsi, totali, unita, altezza)} />
        <path class="curva" d={curva(totali, unita, altezza)} />
      </svg>
      {#each totali as n, i (i)}<i class="punto" style:left={centro(i)} style:bottom="{n * unita}px"></i>{/each}
    {/if}
  </div>
  {#if assi}
    <div class="giorni" aria-hidden="true">
      {#each colonne as c, i (i)}<span class:oggi={c.oggi}>{c.etichetta}</span>{/each}
    </div>
  {/if}
</div>

<style>
  .grafico { --punto: 11px; display: flex; flex-direction: column; gap: 12px; min-width: 0; padding-top: 6px; }
  .grafico.strette { --punto: 5px; }
  .piano { position: relative; }
  .linea { position: absolute; top: 0; bottom: 0; width: 1px; margin-left: -.5px; background: var(--filetto); }
  svg { position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; }
  .pub { fill: var(--accento); fill-opacity: .35; }
  .priv { fill: var(--attenuato); fill-opacity: .75; }
  .cor { fill: var(--corsi); fill-opacity: .75; }
  .curva { fill: none; stroke: var(--accento); stroke-width: 2; stroke-linecap: round; vector-effect: non-scaling-stroke; }
  .punto { position: absolute; width: var(--punto); height: var(--punto); margin: 0 0 calc(var(--punto) / -2) calc(var(--punto) / -2); border-radius: 50%; background: var(--accento); }
  .blocchi .piano { border-bottom: 1px solid var(--inchiostro); }
  /* Colonne tutte larghe uguali: ogni blocco sta a metà del suo giorno, come i pallini della curva. */
  .colonne { position: absolute; inset: 0; display: flex; }
  .colonna { flex: 1; min-width: 0; display: flex; justify-content: center; align-items: flex-end; }
  .pila { width: 36%; display: flex; flex-direction: column-reverse; gap: 1px; }
  .strette .pila { width: 70%; }
  .pila i { display: block; }
  .pila .pub { background: var(--accento); }
  .pila .priv { background: var(--attenuato); }
  .pila .cor { background: var(--corsi); }
  .giorni { display: flex; font-family: var(--font-dati); font-size: var(--t-xs); color: var(--inchiostro-2); }
  .giorni span { flex: 1; min-width: 0; display: flex; justify-content: center; white-space: nowrap; }
  .oggi { font-weight: 700; color: var(--inchiostro); }
</style>
