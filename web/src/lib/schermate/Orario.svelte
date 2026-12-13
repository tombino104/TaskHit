<script lang="ts">
  import { t } from '../i18n';
  // L'orario settimanale della classe: lo leggono tutti, lo compilano i rappresentanti.
  import Icona from '../ui/Icona.svelte';
  import { api, type RigaOrario } from '../api';
  import { app, avvisa, messaggio, sincronizza } from '../store.svelte';
  import { onMount } from 'svelte';
  import { giornoBreve } from '../dates';
  import { proveInSettimana } from '../events';
  import { orologio } from '../orologio.svelte';

  // Il primo gennaio 2024 era un lunedì: i nomi dei giorni seguono la lingua scelta.
  const GIORNI = Array.from({ length: 6 }, (_, i) => giornoBreve(new Date(2024, 0, 1 + i)));
  const MAX_ORE = 14;
  // Si legge dalla copia del dispositivo: c'è anche quando il server non risponde.
  const orario = $derived(app.orario);
  let errore = $state('');
  let bozza = $state<RigaOrario[] | null>(null);
  let occupato = $state(false);
  /** Una cella è «id della materia» oppure «id|aula». */
  const leggi = (c: string) => { const [idm = '', ...resto] = c.split('|'); return { id: idm, aula: resto.join('|') }; };
  const unisci = (idm: string, aula: string) => (idm ? (aula.trim() ? `${idm}|${aula.replaceAll('|', '').trim()}` : idm) : '');
  const materie = $derived(app.meta?.tags.filter((x) => !x.mia) ?? []);
  const materia = (c: string) => materie.find((m) => m.id === leggi(c).id);
  /** Le ore uguali una sotto l'altra, nello stesso giorno, diventano un blocco solo (come le ore doppie). */
  const blocchi = $derived.by(() => {
    const righe = orario?.rows ?? [];
    const g = righe.map((r) => r.cells.map((c) => ({ c, span: 1, salta: false })));
    for (let d = 0; d < GIORNI.length; d++) {
      for (let r = 0; r < righe.length; r++) {
        const cella = g[r]![d]!;
        if (cella.salta || !cella.c || !materia(cella.c)) continue;
        while (r + cella.span < righe.length && g[r + cella.span]![d]!.c === cella.c) { g[r + cella.span]![d]!.salta = true; cella.span++; }
      }
    }
    return g;
  });
  /** Verifiche e interrogazioni di questa settimana (la domenica, della prossima): un pallino sull'ora della materia. */
  const prove = $derived(proveInSettimana(app.eventi, app.meta, orologio.adesso));
  const prossima = $derived(orologio.adesso.getDay() === 0);
  /** Per ogni giorno, le prove sulla prima ora della loro materia; quelle senza un'ora quel giorno vanno sul giorno. */
  const segni = $derived.by(() => {
    const celle = new Map<string, string[]>();
    const giorno = new Map<number, string[]>();
    const righe = orario?.rows ?? [];
    for (const [d, lista] of prove) {
      for (const e of lista) {
        const r = righe.findIndex((x, i) => !blocchi[i]?.[d]?.salta && !!e.tag_id && leggi(x.cells[d] ?? '').id === e.tag_id);
        const k = r >= 0 ? `${r}-${d}` : null;
        if (k) celle.set(k, [...(celle.get(k) ?? []), e.title]);
        else giorno.set(d, [...(giorno.get(d) ?? []), e.title]);
      }
    }
    return { celle, giorno };
  });
  const classe = $derived(app.meta?.groups.find((g) => g.mine && g.kind === 'classe')?.name);
  // Lunedì = 0 … domenica = 6: oggi si evidenzia solo nei giorni di lezione.
  const oggi = (new Date().getDay() + 6) % 7;

  let cercando = $state(false);
  async function carica() {
    cercando = true;
    try { await sincronizza(); errore = ''; } catch (e) { errore = messaggio(e); }
    cercando = false;
  }
  onMount(() => { void carica(); });

  const vuota = (n: number): RigaOrario => ({ label: `${n}a`, time: '', cells: Array(GIORNI.length).fill('') });
  function modifica() {
    const righe = orario!.rows.map((r) => ({ label: r.label, time: r.time ?? '', cells: [...r.cells] }));
    bozza = righe.length ? righe : Array.from({ length: 6 }, (_, i) => vuota(i + 1));
    errore = '';
  }
  async function salva(ev: SubmitEvent) {
    ev.preventDefault();
    occupato = true; errore = '';
    try { await api.salvaOrario(bozza!); bozza = null; await carica(); avvisa(t('Salvato.')); }
    catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }
</script>

<div class="schermata con-menu orario">
  <a href="#/oggi" class="torna"><Icona nome="sinistra" size={20} />{t('Oggi')}</a>
  <h1 class="intesta sottolineato">{t('Orario')}</h1>
  {#if classe}<p class="dato">{classe}</p>{/if}

  {#if errore}<p class="errore" role="alert">{errore}</p>{/if}

  {#if bozza}
    <form onsubmit={salva}>
      <div class="tabella" role="group" aria-label={t('Modifica orario')}>
        <table>
          <thead><tr><th scope="col"><span class="nascosto">{t('Ora')}</span></th>{#each GIORNI as g (g)}<th scope="col" class="dato">{g}</th>{/each}</tr></thead>
          <tbody>
            {#each bozza as r, i (i)}
              <tr>
                <th scope="row"><input class="ora" aria-label={t('Nome dell\'ora {n}', { n: i + 1 })} bind:value={r.label} maxlength="20" />
                    <input class="ora quando" aria-label={t('Orario dell\'ora {n}', { n: i + 1 })} placeholder="8:00 - 9:05" bind:value={r.time} maxlength="20" /></th>
                {#each r.cells as _, d (d)}
                  <td>
                    <select aria-label={t('{giorno}, ora {n}', { giorno: GIORNI[d]!, n: i + 1 })} value={leggi(r.cells[d]!).id}
                      onchange={(e) => (r.cells[d] = unisci(e.currentTarget.value, leggi(r.cells[d]!).aula))} style:border-left-color={materia(r.cells[d]!)?.color}>
                      <option value="">—</option>
                      {#each materie as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
                    </select>
                    <input class="aula" placeholder={t('Aula')} maxlength="20" disabled={!leggi(r.cells[d]!).id} aria-label={t('Aula, {giorno}, ora {n}', { giorno: GIORNI[d]!, n: i + 1 })}
                      value={leggi(r.cells[d]!).aula} oninput={(e) => (r.cells[d] = unisci(leggi(r.cells[d]!).id, e.currentTarget.value))} />
                  </td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <div class="barra">
        <button type="button" class="pulsante" disabled={bozza.length >= MAX_ORE} onclick={() => bozza!.push(vuota(bozza!.length + 1))}>{t('+ Aggiungi ora')}</button>
        <button type="button" class="pulsante" disabled={!bozza.length} onclick={() => bozza!.pop()}>{t('Togli ultima ora')}</button>
      </div>
      <button class="pulsante pieno grande" disabled={occupato || !app.online} aria-busy={occupato}>{t('Salva')}</button>
      <button type="button" class="pulsante" onclick={() => (bozza = null)}>{t('Annulla')}</button>
    </form>
  {:else if orario}
    {#if orario.rows.length}
      <div class="tabella">
        <table>
          <thead><tr><th scope="col"><span class="nascosto">{t('Ora')}</span></th>{#each GIORNI as g, d (g)}<th scope="col" class="dato" class:oggi={d === oggi && !prossima}>{g}{#if segni.giorno.has(d)}<span class="segno" title={segni.giorno.get(d)!.join(', ')}></span><span class="nascosto">{`, ${segni.giorno.get(d)!.join(', ')}`}</span>{/if}</th>{/each}</tr></thead>
          <tbody>
            {#each orario.rows as r, i (i)}
              <tr>
                <th scope="row" class="mono">{r.label}{#each (r.time ?? '').split(/\s*[-–—]\s*/).filter(Boolean) as pezzo, p (p)}<span class="quando">{pezzo}</span>{/each}</th>
                {#each blocchi[i]! as b, d (d)}
                  {#if !b.salta}
                    {@const segno = segni.celle.get(`${i}-${d}`)}
                    <td rowspan={b.span} class:oggi={d === oggi && !prossima} class:piena={!!materia(b.c)} style:--colore={materia(b.c)?.color}>
                      {#if segno}<span class="segno" title={segno.join(', ')}></span><span class="nascosto">{`${segno.join(', ')}: `}</span>{/if}
                      {#if materia(b.c)}<span class="materia">{materia(b.c)!.name}</span>{#if leggi(b.c).aula}<span class="sala">{leggi(b.c).aula}</span>{/if}{/if}
                    </td>
                  {/if}
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if prove.size}
        <div class="prove">
          <p class="dato occhiello"><span class="segno fermo" aria-hidden="true"></span>{prossima ? t('Verifiche e interrogazioni della prossima settimana') : t('Verifiche e interrogazioni di questa settimana')}</p>
          <ul>
            {#each [...prove] as [d, lista] (d)}
              {#each lista as e (e.id)}<li><a href="#/evento/{e.id}"><span class="dato quando-prova">{GIORNI[d]}</span>{e.title}</a></li>{/each}
            {/each}
          </ul>
        </div>
      {/if}
    {:else}
      <p class="vuoto">{orario.can_edit ? t('L\'orario non è ancora stato inserito. Compilalo tu.') : t('L\'orario non è ancora stato inserito. Lo compilano i rappresentanti.')}</p>
    {/if}
    {#if orario.can_edit}
      <button type="button" class="pulsante pieno grande" disabled={!app.online} onclick={modifica}>{orario.rows.length ? t('Modifica orario') : t('Compila orario')}</button>
    {/if}
  {:else if cercando}
    <p class="dato" role="status">{t('Caricamento…')}</p>
  {:else if !errore}
    <p class="vuoto">{t('L\'orario non è ancora su questo dispositivo: serve la connessione per scaricarlo la prima volta.')}</p>
  {/if}
</div>

<style>
  .orario { --margine: 12px; gap: 16px; }
  .intesta { margin-top: -8px; font-size: clamp(42px, 12vw, 54px); }
  form { display: flex; flex-direction: column; gap: 12px; }
  .barra { display: flex; flex-wrap: wrap; gap: 8px; }
  .tabella { overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; }
  form table { min-width: 660px; }
  th, td { padding: 8px 2px; border-bottom: 1px solid var(--filetto); text-align: center; font-size: var(--t-xs); line-height: 1.25; hyphens: manual; vertical-align: middle; }
  /* Le parole non si spezzano mai: se la settimana non ci sta, la tabella scorre di lato e le ore restano ferme. */
  tr > th:first-child { position: sticky; left: 0; z-index: 1; background: var(--sfondo); }
  @media (min-width: 560px) { th, td { font-size: var(--t-m); padding: 10px 6px; } }
  /* Su schermo largo la tabella usa lo spazio: le materie non si spezzano. */
  @media (min-width: 900px) { .orario { --margine: 24px; max-width: 1040px; } th, td { font-size: var(--t-b); } tbody td { height: 66px; } }
  thead th { border-bottom: 1px solid var(--inchiostro); }
  tbody th { width: 44px; text-align: left; font-weight: 500; }
  .oggi { background: color-mix(in srgb, var(--accento) 12%, transparent); }
  input { width: 100%; min-width: 0; padding: 6px 4px; border: 1px solid var(--filetto); border-radius: 0; background: var(--superficie); font: inherit; font-size: var(--t-s); text-align: center; }
  input.ora { text-align: left; }
  input.quando { margin-top: 4px; font-size: var(--t-xs); }
  th .quando { display: block; margin-top: 2px; font-size: 0.8em; font-weight: 400; color: var(--attenuato); }
  select { width: 100%; min-width: 0; padding: 6px 2px; border: 1px solid var(--filetto); border-left: 4px solid var(--filetto); border-radius: 0; background: var(--superficie); font: inherit; font-size: var(--t-s); }
  tbody td { height: 58px; }
  tbody th { vertical-align: top; padding-top: 6px; }
  td.piena { padding: 4px 3px; border: 2px solid var(--sfondo); background: color-mix(in srgb, var(--colore) 42%, var(--superficie)); font-weight: 600; }
  .materia { display: block; }
  .sala { display: block; margin-top: 2px; font-size: 0.85em; font-style: italic; font-weight: 400; }
  /* Il pallino delle verifiche: piccolo, nell'angolo, e si accende piano. */
  td, thead th { position: relative; }
  .segno { position: absolute; top: 5px; right: 5px; width: 8px; height: 8px; border-radius: 50%; background: var(--accento); box-shadow: 0 0 0 2px var(--sfondo); }
  thead .segno { top: 3px; right: 2px; }
  .segno.fermo { position: static; display: inline-block; flex: none; }
  @media (prefers-reduced-motion: no-preference) {
    .segno:not(.fermo) { animation: accende 2.4s ease-in-out infinite; }
  }
  @keyframes accende { 0%, 100% { box-shadow: 0 0 0 2px var(--sfondo); } 50% { box-shadow: 0 0 0 2px var(--sfondo), 0 0 0 6px color-mix(in srgb, var(--accento) 35%, transparent); } }
  .prove { display: flex; flex-direction: column; gap: 6px; }
  .prove ul { list-style: none; display: flex; flex-direction: column; }
  .prove a { display: flex; align-items: baseline; gap: 10px; min-height: 44px; padding: 10px 0; border-bottom: 1px solid var(--filetto); font-size: var(--t-m); }
  .quando-prova { min-width: 3ch; color: var(--attenuato); text-transform: capitalize; }
  input.aula { margin-top: 4px; font-size: var(--t-xs); }
</style>
