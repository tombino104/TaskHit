<script lang="ts">
  import { t } from '../i18n';
  import Icona from '../ui/Icona.svelte';
  import RigaEvento from '../ui/RigaEvento.svelte';
  import Sblocco from '../ui/Sblocco.svelte';
  import Fasce from '../ui/Fasce.svelte';
  import Settimana from '../ui/Settimana.svelte';
  import Grafico from '../ui/Grafico.svelte';
  import Filtri from './Filtri.svelte';
  import { app } from '../store.svelte';
  import { orologio } from '../orologio.svelte';
  import { largo } from '../schermo.svelte';
  import { rotta, scambia } from '../router.svelte';
  import { aCasa, aFascia, fasce, filtra, filtriAttivi, giorniACasa, giorniDi, parti, perGiorno, pesaNelGrafico } from '../events';
  import { scorrimento, versoFreccia } from '../scorrimento';
  import { scivola, sfuma } from '../anima';
  import {
    chiave, chiaveValida, daChiave, dataLunga, giornoBreve, grigliaMese, maiuscola, mese, numeroSettimana,
    ora, piuGiorni, piuMesi, settimana,
  } from '../dates';
  import { stato } from './vistaCalendario.svelte';

  // Un giorno nell'indirizzo (#/calendario/2026-11-26) diventa quello selezionato. Vale una volta sola:
  // poi sparisce dall'indirizzo, così tornando da un evento si resta dove si era arrivati.
  $effect(() => {
    if (!chiaveValida(rotta.arg)) return;
    stato.giorno = rotta.arg;
    scambia('calendario');
  });

  const vista = $derived(stato.vista ?? (largo.attivo ? 'settimana' : 'mese'));
  const oggi = $derived(chiave(orologio.adesso));
  const scelto = $derived(daChiave(stato.giorno ?? oggi));
  const visibili = $derived(filtra(app.eventi, app.filtri));
  const giorni = $derived(perGiorno(visibili));
  const sett = $derived(settimana(scelto));
  const periodo = $derived(
    vista === 'mese' ? grigliaMese(scelto).filter((d) => d.getMonth() === scelto.getMonth()) : vista === 'settimana' ? sett : [scelto],
  );
  const nelPeriodo = (eventi: typeof app.eventi) => {
    const chiavi = new Set(periodo.map(chiave));
    return eventi.filter((e) => giorniDi(e).some((k) => chiavi.has(k))).length;
  };
  const casa = $derived(giorniACasa(visibili, app.meta));
  const delGiorno = $derived(giorni.get(chiave(scelto)) ?? []);
  /** Gli eventi disegnati come linee continue. */
  const lunghi = $derived(visibili.filter((e) => aFascia(app.meta, e)));
  const settimaneMese = $derived.by(() => {
    const g = grigliaMese(scelto);
    return Array.from({ length: 6 }, (_, i) => {
      const date = g.slice(i * 7, i * 7 + 7);
      const chiavi = date.map(chiave);
      // Gli eventi lunghi e quelli di un giorno stanno nelle stesse righe, ognuno una volta sola.
      const tutti = new Map([...lunghi, ...chiavi.flatMap((k) => giorni.get(k) ?? [])].map((e) => [e.id, e]));
      return { date, linee: fasce([...tutti.values()], chiavi) };
    });
  });
  /** L'ora di adesso nell'elenco di oggi: prima del primo evento non ancora iniziato. */
  const primaDi = $derived.by(() => {
    const l = giorni.get(oggi) ?? [];
    return l.find((e) => e.starts_at * 1000 > orologio.adesso.getTime())?.id ?? null;
  });
  const intervallo = $derived.by(() => {
    const [a, b] = [sett[0]!, sett[6]!];
    return a.getMonth() === b.getMonth() ? { numeri: `${a.getDate()} — ${b.getDate()}`, mese: mese(a) }
      : { numeri: `${a.getDate()} ${mese(a).slice(0, 3)} — ${b.getDate()}`, mese: mese(b).slice(0, 3) };
  });
  const classe = $derived(app.meta?.groups.find((g) => g.mine && g.kind === 'classe')?.name);
  const graficoAttivo = $derived(!!app.meta?.plugins.grafico.user && !!app.meta.plugins.grafico.instance);
  const colonne = $derived(sett.map((d) => {
    const l = (giorni.get(chiave(d)) ?? []).filter((e) => pesaNelGrafico(app.meta, e));
    return { etichetta: giornoBreve(d), nome: dataLunga(d), ...parti(app.meta, l) };
  }));

  function scorri(verso: number) {
    const d = vista === 'mese' ? piuMesi(scelto, verso) : piuGiorni(scelto, verso * (vista === 'settimana' ? 7 : 1));
    stato.giorno = chiave(d);
  }

  /** Le frecce della tastiera fanno come quelle a schermo, nella vista aperta. */
  function tasto(e: KeyboardEvent) {
    const verso = versoFreccia(e);
    if (!verso || document.querySelector('dialog[open]')) return;
    e.preventDefault();
    scorri(verso);
  }

  // Cambiando periodo (frecce, dito, trackpad, «Oggi») il contenuto entra dalla parte giusta.
  let radice = $state<HTMLElement>();
  const intero = $derived(vista === 'mese' ? chiave(scelto).slice(0, 7) : chiave(vista === 'settimana' ? sett[0]! : scelto));
  let mostrato: { vista: string; periodo: string; giorno: string } | null = null;
  $effect(() => {
    const nuovo = { vista, periodo: intero, giorno: chiave(scelto) };
    const prima = mostrato;
    mostrato = nuovo;
    if (!prima || !radice) return;
    const corpo = radice.querySelectorAll(':scope > :not(.testata)');
    if (nuovo.vista !== prima.vista) sfuma(corpo);
    else if (nuovo.periodo !== prima.periodo) {
      const tutto = [...corpo, ...radice.querySelectorAll('.testata h1, .testata .anno')];
      sfuma(tutto);
      scivola(tutto, nuovo.periodo > prima.periodo ? 1 : -1);
    } else if (nuovo.giorno !== prima.giorno) sfuma(radice.querySelectorAll(':scope > .giornata'));
  });
  const LINEE_NEL_MESE = 4;
  /** Le materie che hanno una linea in questo mese: toccandone una restano accese solo le sue. */
  const materieDelMese = $derived.by(() => {
    const ids = new Set(settimaneMese.flatMap((s) => s.linee.filter((f) => !aCasa(app.meta, f.evento)).map((f) => f.evento.tag_id)));
    return app.meta?.tags.filter((m) => ids.has(m.id)) ?? [];
  });
  let evidenziata = $state<string | null>(null);
  const solo = $derived(materieDelMese.some((m) => m.id === evidenziata) ? evidenziata : null);
  /** Sul telefono le materie stanno in due righe al massimo, che scorrono di lato. */
  const file = $derived.by(() => {
    const meta = materieDelMese.length > 3 ? Math.ceil(materieDelMese.length / 2) : materieDelMese.length;
    return [materieDelMese.slice(0, meta), materieDelMese.slice(meta)].filter((f) => f.length);
  });
  const VISTE = [['giorno', t('Giorno')], ['settimana', t('Settimana')], ['mese', t('Mese')]] as const;
  const unita = $derived(vista === 'mese' ? [t('Mese precedente'), t('Mese successivo')] : vista === 'settimana' ? [t('Settimana precedente'), t('Settimana successiva')] : [t('Giorno precedente'), t('Giorno successivo')]);
</script>

<svelte:window onkeydown={tasto} />

{#snippet lineaOra()}
  <div class="linea-adesso"><time class="mono">{ora(orologio.adesso.getTime() / 1000)}</time></div>
{/snippet}

<div class="schermata con-menu calendario" class:ampia={vista === 'settimana'} bind:this={radice} use:scorrimento={scorri}>
  <div class="testata">
  <div class="cima">
  <header class:sett={vista === 'settimana'}>
    <div class="intestazione">
      {#if vista === 'settimana'}
        <span class="dato occhio">{t('Settimana {n}', { n: numeroSettimana(scelto) })}{classe ? ` · ${t('Classe {nome}', { nome: classe })}` : ''}</span>
        <h1 class="settimanale">{intervallo.numeri} <em>{intervallo.mese}</em></h1>
      {:else}
        <h1>{maiuscola(mese(scelto))}</h1>
        <span class="mono anno">{scelto.getFullYear()}</span>
      {/if}
    </div>
    <div class="frecce">
      <button type="button" class="tondo" aria-label={unita[0]} onclick={() => scorri(-1)}><Icona nome="sinistra" size={20} /></button>
      <button type="button" class="adesso" onclick={() => (stato.giorno = oggi)}>{t('Oggi')}</button>
      <button type="button" class="tondo" aria-label={unita[1]} onclick={() => scorri(1)}><Icona nome="destra" size={20} /></button>
    </div>
  </header>

  <div class="barra">
    <div role="group" aria-label={t('Vista')} class="segmenti viste">
      {#each VISTE as [id, nome] (id)}
        <button type="button" aria-pressed={vista === id} onclick={() => (stato.vista = id)}>{nome}</button>
      {/each}
    </div>
    <button type="button" class="filtra" onclick={() => (stato.filtriAperti = true)}>
      <Icona nome="filtro" size={18} />{t('Filtra')}{#if filtriAttivi(app.filtri, app.meta)}<span class="pallino">{filtriAttivi(app.filtri, app.meta)}</span>{/if}
    </button>
  </div>
  </div>
  </div>

  <Sblocco />

  {#if vista === 'mese'}
    <div class="mese">
      <div class="sigle" aria-hidden="true">{#each sett as d, i (i)}<span>{giornoBreve(d).toUpperCase()}</span>{/each}</div>
      <div class="griglia">
        {#each settimaneMese as s (chiave(s.date[0]!))}
          {@const righe = Math.min(LINEE_NEL_MESE, s.linee.reduce((n, f) => Math.max(n, f.riga + 1), 0))}
          <div class="riga-mese" class:altro-mese={s.date.every((d) => d.getMonth() !== scelto.getMonth())} style:--linee={righe}>
            {#each s.date as d (chiave(d))}
              {@const k = chiave(d)}
              {@const fuori = d.getMonth() !== scelto.getMonth()}
              {@const l = giorni.get(k) ?? []}
              <button type="button" class:fuori class:presente={k === oggi} aria-pressed={k === chiave(scelto)}
                      aria-label="{dataLunga(d)}{casa.has(k) ? `, ${t('senza verifiche')}` : ''}{l.length ? `, ${l.length === 1 ? t('1 evento') : t('{n} eventi', { n: l.length })}` : ''}"
                      onclick={() => (stato.giorno = k)}>
                <span class="numero">{d.getDate()}</span>
              </button>
            {/each}
            {#if righe}<div class="linee"><Fasce linee={s.linee} massimo={LINEE_NEL_MESE} {solo} /></div>{/if}
          </div>
        {/each}
      </div>
      {#if materieDelMese.length > 1}
        <div class="scelte chiave-colori" role="group" aria-label={t('Metti in risalto una materia')}>
          {#each file as fila, i (i)}
            <div class="fila">
              {#each fila as m (m.id)}
                <button type="button" class="scelta contorno" aria-pressed={solo === m.id} onclick={() => (evidenziata = solo === m.id ? null : m.id)}><i class="quadratino grande" style:background={m.color}></i>{m.name}</button>
              {/each}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}

  {#if vista !== 'settimana'}
    <section aria-live="polite" class="giornata">
      <div class="titolo-giorno">
        <h2>{dataLunga(scelto)}</h2>
        <span class="dato">{delGiorno.length === 1 ? t('1 evento') : t('{n} eventi', { n: delGiorno.length })}</span>
      </div>
      {#each delGiorno as e (e.id)}
        <RigaEvento evento={e} compatta={vista === 'mese'} />
      {:else}
        <p class="vuoto">{t('Giornata libera. Nessun evento.')}</p>
      {/each}
    </section>
  {:else if largo.attivo}
    <Settimana date={sett} {giorni} {lunghi} sotto={graficoAttivo ? carico : undefined} />
    {#snippet carico()}
      <section class="carico" aria-label={t('Plugin: carico della settimana')}>
        <div class="legenda">
          <span class="dato">{t('Plugin · Carico della settimana')}</span>
          <span class="chiavi"><span><i class="quadratino grande pub"></i>{t('Pubblici')}</span><span><i class="quadratino grande priv"></i>{t('Privati')}</span><span><i class="quadratino grande cor"></i>{t('Corsi')}</span></span>
        </div>
        <!-- Rientrato quanto la colonna delle ore: ogni pallino o blocco cade a metà del suo giorno. -->
        <div class="sotto-i-giorni"><Grafico {colonne} periodo="questa settimana" altezza={84} assi={false} blocchi={app.grafico === 'blocchi'} /></div>
      </section>
    {/snippet}
  {:else}
    {#each sett as d (chiave(d))}
      {@const k = chiave(d)}
      {@const l = giorni.get(k) ?? []}
      <section class="giornata" class:presente={k === oggi}>
        <h2 class="dato occhiello"><span>{#if k === oggi}<i class="punto" aria-hidden="true"></i>{/if}{dataLunga(d)}</span><span>{l.length}</span></h2>
        {#each l as e (e.id)}
          {#if k === oggi && e.id === primaDi}{@render lineaOra()}{/if}
          <RigaEvento evento={e} compatta />
        {:else}
          <p class="vuoto stretto">{t('Libero')}</p>
        {/each}
        {#if k === oggi && primaDi === null}{@render lineaOra()}{/if}
      </section>
    {/each}
  {/if}
</div>

{#if stato.filtriAperti}
  <Filtri onclose={() => (stato.filtriAperti = false)} conta={(f) => nelPeriodo(filtra(app.eventi, f))} />
{/if}

<style>
  .calendario { --margine: 20px; gap: 12px; touch-action: pan-y; }
  .cima { display: flex; flex-direction: column; gap: 12px; }
  header { display: flex; align-items: flex-end; justify-content: space-between; gap: 8px; padding: 0 4px; }
  /* In settimana il titolo cambia lunghezza: le frecce stanno sopra, a destra, e non si spostano. */
  header.sett { display: grid; grid-template-columns: minmax(0, 1fr) auto; grid-template-areas: 'occhio frecce' 'titolo titolo'; align-items: center; row-gap: 4px; }
  header.sett .intestazione { display: contents; }
  header.sett .occhio { grid-area: occhio; width: auto; }
  header.sett h1 { grid-area: titolo; }
  header.sett .frecce { grid-area: frecce; }
  .testata { container-type: inline-size; }
  .intestazione { display: flex; flex-wrap: wrap; align-items: baseline; column-gap: 8px; }
  h1 { font-size: clamp(46px, 15vw, 60px); line-height: .9; letter-spacing: -.01em; }
  .occhio { width: 100%; }
  h1.settimanale { font-size: clamp(38px, 11vw, 64px); line-height: .95; }
  h1 em { color: var(--inchiostro-2); }
  .anno { width: 100%; font-size: var(--t-s); color: var(--inchiostro-2); }
  .frecce { display: flex; align-items: center; }
  .adesso { height: 44px; padding: 0 10px; border: 1px solid var(--filetto); font-size: var(--t-s); }
  .barra { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 0 4px; }
  .viste > * { flex: none; min-height: 44px; font-size: var(--t-s); }
  .viste > [aria-pressed='false'] { color: var(--inchiostro-2); }
  .filtra { display: flex; align-items: center; gap: 6px; min-height: 44px; padding: 0 4px; font-size: var(--t-s); }
  .mese { display: flex; flex-direction: column; }
  .chiave-colori { flex-direction: column; flex-wrap: nowrap; gap: 8px; margin: 0 calc(-1 * var(--margine)); padding: 12px calc(var(--margine) + 4px) 4px; overflow-x: auto; scrollbar-width: none; }
  .fila { display: flex; gap: 6px; width: max-content; }
  .chiave-colori .scelta { flex: none; white-space: nowrap; min-height: 32px; padding: 0 8px; gap: 6px; font-size: var(--t-s); }
  .chiave-colori .scelta[aria-pressed='true'] { border-color: var(--inchiostro); box-shadow: inset 0 0 0 1px var(--inchiostro); font-weight: 600; }
  .sigle { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); font-family: var(--font-dati); font-size: var(--t-xs); letter-spacing: .06em; color: var(--attenuato); border-bottom: 1px solid var(--inchiostro); padding-bottom: 6px; text-align: center; }
  .griglia { display: flex; flex-direction: column; }
  /* Le linee stanno sopra le caselle, sotto il numero del giorno: il tocco passa sotto. */
  .riga-mese { position: relative; display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); }
  /* Sul telefono una settimana tutta del mese dopo non serve: il giorno scelto sale. */
  @media (max-width: 899px) { .riga-mese.altro-mese { display: none; } }
  .linee { position: absolute; left: 0; right: 0; top: 33px; pointer-events: none; }
  .griglia button { min-height: 52px; border-bottom: 1px solid var(--filetto); padding: 5px 4px 4px; display: flex; flex-direction: column; align-items: center; gap: 4px; }
  .griglia button[aria-pressed='true'] { background: var(--superficie); outline: 1px solid var(--inchiostro); outline-offset: -1px; }
  .griglia button:focus-visible { outline: 2px solid var(--accento); outline-offset: -2px; }
  .numero { font-size: var(--t-m); line-height: 1; width: 24px; height: 24px; border-radius: 50%; display: flex; align-items: center; justify-content: center; }
  button[aria-pressed='true'] .numero, .griglia .presente .numero { font-weight: 600; }
  .griglia .presente .numero { background: var(--inchiostro); color: var(--sfondo); }
  .fuori .numero { color: var(--attenuato); }
  .giornata .occhiello > span:first-child { display: flex; align-items: center; gap: 6px; }
  .giornata.presente .occhiello { color: var(--inchiostro); }
  .punto { width: 8px; height: 8px; border-radius: 50%; background: var(--accento); }
  .linea-adesso { display: flex; align-items: center; gap: 6px; margin-top: 8px; font-size: var(--t-xs); color: var(--accento); }
  .linea-adesso::after { content: ''; flex: 1; height: 2px; background: var(--accento); }
  .giornata { display: flex; flex-direction: column; padding: 4px 4px 0; }
  .titolo-giorno { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; padding-bottom: 6px; border-bottom: 1px solid var(--inchiostro); }
  .titolo-giorno h2 { font-style: italic; font-size: var(--t-3xl); line-height: 1.1; }
  .vuoto { padding: 18px 0; font-size: var(--t-m); color: var(--attenuato); }
  .vuoto.stretto { padding: 8px 0; }

  @media (min-width: 900px) {
    .calendario { max-width: 1180px; }
    .griglia button { min-height: 92px; }
    .chiave-colori { flex-direction: row; flex-wrap: wrap; gap: 8px 6px; margin: 0; padding: 12px 0 0; overflow: visible; }
    .fila { display: contents; }
    .numero { font-size: var(--t-b); width: 28px; height: 28px; }
    .calendario.ampia { max-width: none; --margine: 36px; gap: 24px; }
    header, .barra, .giornata { padding-left: 0; padding-right: 0; }
    .frecce { gap: 8px; }
    .frecce .tondo { width: 40px; height: 40px; border: 1px solid var(--filetto); }
    .adesso { height: 40px; padding: 0 14px; font-size: var(--t-m); }
    /* I comandi stanno sempre a destra, e il loro posto non dipende da quanto è lungo il titolo. */
    .cima { display: grid; grid-template-columns: minmax(0, 1fr); grid-template-areas: 'titolo' 'frecce' 'barra'; gap: 12px 24px; border-bottom: 1px solid var(--inchiostro); padding-bottom: 16px; }
    header, header.sett { display: contents; }
    .intestazione, header.sett .intestazione { display: flex; grid-area: titolo; }
    header.sett .occhio { width: 100%; }
    .frecce { grid-area: frecce; justify-self: end; }
    .barra { grid-area: barra; justify-self: end; flex-wrap: wrap; justify-content: flex-end; }
    @container (min-width: 700px) {
      .cima { grid-template-columns: minmax(0, 1fr) auto; grid-template-areas: 'titolo frecce' 'titolo barra'; align-items: end; }
    }
    @container (min-width: 1200px) {
      .cima { grid-template-columns: minmax(0, 1fr) auto auto; grid-template-areas: 'titolo frecce barra'; }
    }
    .viste > * { min-height: 38px; padding: 0 14px; font-size: var(--t-m); }
  }

  .carico { display: flex; flex-direction: column; gap: 8px; margin-top: 22px; }
  .sotto-i-giorni { padding-left: var(--asse); }
  .legenda { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 8px; }
  .chiavi { display: flex; gap: 16px; font-size: var(--t-s); color: var(--inchiostro-2); }
  .chiavi > span { display: flex; align-items: center; gap: 6px; }
  .pub { background: var(--accento); }
  .priv { background: var(--attenuato); }
  .cor { background: var(--corsi); }
</style>
