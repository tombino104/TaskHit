<script lang="ts">
  import { t } from '../i18n';
  import Icona from '../ui/Icona.svelte';
  import RigaEvento from '../ui/RigaEvento.svelte';
  import Sblocco from '../ui/Sblocco.svelte';
  import Fasce from '../ui/Fasce.svelte';
  import Grafico from '../ui/Grafico.svelte';
  import Filtri from './Filtri.svelte';
  import { app } from '../store.svelte';
  import { orologio } from '../orologio.svelte';
  import { largo } from '../schermo.svelte';
  import { rotta } from '../router.svelte';
  import { aCasa, aFascia, colore, fasce, filtra, filtriAttivi, giorniACasa, giorniDi, interoGiorno, perGiorno, riassunto, materiaDi } from '../events';
  import { scorrimento } from '../scorrimento';
  import {
    chiave, chiaveValida, daChiave, dataLunga, giornoBreve, grigliaMese, maiuscola, mese, numeroSettimana,
    ora, piuGiorni, piuMesi, settimana,
  } from '../dates';
  import { stato } from './vistaCalendario.svelte';

  // Un giorno nell'indirizzo (#/calendario/2026-11-26) diventa quello selezionato.
  $effect(() => { if (chiaveValida(rotta.arg)) stato.giorno = rotta.arg; });

  const vista = $derived(stato.vista ?? (largo.attivo ? 'settimana' : 'mese'));
  const oggi = $derived(chiave(orologio.adesso));
  const scelto = $derived(daChiave(stato.giorno ?? oggi));
  const giorni = $derived(perGiorno(filtra(app.eventi, app.filtri)));
  const sett = $derived(settimana(scelto));
  const periodo = $derived(
    vista === 'mese' ? grigliaMese(scelto).filter((d) => d.getMonth() === scelto.getMonth()) : vista === 'settimana' ? sett : [scelto],
  );
  const nelPeriodo = (eventi: typeof app.eventi) => {
    const chiavi = new Set(periodo.map(chiave));
    return eventi.filter((e) => giorniDi(e).some((k) => chiavi.has(k))).length;
  };
  /** Vacanze e stage segnano i giorni anche quando i filtri li nascondono. */
  const casa = $derived(giorniACasa(app.eventi, app.meta));
  const delGiorno = $derived(giorni.get(chiave(scelto)) ?? []);
  /** Gli eventi disegnati come linee: quelli filtrati, più vacanze e stage che si vedono sempre. */
  const lunghi = $derived.by(() => {
    const visibili = filtra(app.eventi, app.filtri);
    const nascosti = app.eventi.filter((e) => aCasa(app.meta, e) && !visibili.includes(e));
    return [...visibili.filter((e) => aFascia(app.meta, e)), ...nascosti];
  });
  /** Quelli di un giorno che non sono già una linea. */
  const singoli = (k: string) => (giorni.get(k) ?? []).filter((e) => !aFascia(app.meta, e));
  const settimaneMese = $derived.by(() => {
    const g = grigliaMese(scelto);
    return Array.from({ length: 6 }, (_, i) => {
      const date = g.slice(i * 7, i * 7 + 7);
      return { date, linee: fasce(lunghi, date.map(chiave)) };
    });
  });
  const lineeSettimana = $derived(fasce(lunghi, sett.map(chiave)));
  const coperto = (i: number) => lineeSettimana.some((f) => f.da <= i && i <= f.a);
  const intervallo = $derived.by(() => {
    const [a, b] = [sett[0]!, sett[6]!];
    return a.getMonth() === b.getMonth() ? { numeri: `${a.getDate()} — ${b.getDate()}`, mese: mese(a) }
      : { numeri: `${a.getDate()} ${mese(a).slice(0, 3)} — ${b.getDate()}`, mese: mese(b).slice(0, 3) };
  });
  const classe = $derived(app.meta?.groups.find((g) => g.mine && g.kind === 'classe')?.name);
  const graficoAttivo = $derived(!!app.meta?.plugins.grafico.user && !!app.meta.plugins.grafico.instance);
  const colonne = $derived(sett.map((d) => {
    const l = (giorni.get(chiave(d)) ?? []).filter((e) => !aCasa(app.meta, e));
    return { etichetta: giornoBreve(d), nome: dataLunga(d), privati: l.filter((e) => e.privato).length, pubblici: l.filter((e) => !e.privato).length };
  }));

  function scorri(verso: number) {
    const d = vista === 'mese' ? piuMesi(scelto, verso) : piuGiorni(scelto, verso * (vista === 'settimana' ? 7 : 1));
    stato.giorno = chiave(d);
  }
  const LINEE_NEL_MESE = 4;
  const VISTE = [['giorno', t('Giorno')], ['settimana', t('Settimana')], ['mese', t('Mese')]] as const;
  const unita = $derived(vista === 'mese' ? [t('Mese precedente'), t('Mese successivo')] : vista === 'settimana' ? [t('Settimana precedente'), t('Settimana successiva')] : [t('Giorno precedente'), t('Giorno successivo')]);
</script>

<div class="schermata con-menu calendario" class:ampia={vista === 'settimana'} use:scorrimento={scorri}>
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
      <Icona nome="filtro" size={18} />{t('Filtra')}{#if filtriAttivi(app.filtri)}<span class="pallino">{filtriAttivi(app.filtri)}</span>{/if}
    </button>
    <a href="#/nuovo/{chiave(scelto)}" class="pulsante pieno nuovo"><Icona nome="piu" size={16} spessore={1.8} />{t('Nuovo evento')}</a>
  </div>
  </div>

  <Sblocco />

  {#if vista === 'mese'}
    <div class="mese">
      <div class="sigle" aria-hidden="true">{#each sett as d, i (i)}<span>{giornoBreve(d).toUpperCase()}</span>{/each}</div>
      <div class="griglia">
        {#each settimaneMese as s (chiave(s.date[0]!))}
          {@const righe = Math.min(LINEE_NEL_MESE, s.linee.reduce((n, f) => Math.max(n, f.riga + 1), 0))}
          <div class="riga-mese" style:--linee={righe}>
            {#each s.date as d (chiave(d))}
              {@const k = chiave(d)}
              {@const fuori = d.getMonth() !== scelto.getMonth()}
              {@const l = giorni.get(k) ?? []}
              <button type="button" class:fuori class:presente={k === oggi} aria-pressed={k === chiave(scelto)}
                      aria-label="{dataLunga(d)}{casa.has(k) ? `, ${t('senza verifiche')}` : ''}{l.length ? `, ${l.length === 1 ? t('1 evento') : t('{n} eventi', { n: l.length })}` : ''}"
                      onclick={() => (stato.giorno = k)}>
                <span class="numero">{d.getDate()}</span>
                <span class="barre">{#each singoli(k).slice(0, 3) as e (e.id)}<i style:background={colore(app.meta, e.tag_id)}></i>{/each}</span>
              </button>
            {/each}
            {#if righe}<div class="linee"><Fasce linee={s.linee} massimo={LINEE_NEL_MESE} /></div>{/if}
          </div>
        {/each}
      </div>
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
    <div class="scorrimento">
      {#if lineeSettimana.length}<div class="fascia-settimana"><Fasce linee={lineeSettimana} collegate /></div>{/if}
      <div class="colonne">
        {#each sett as d, i (chiave(d))}
          {@const k = chiave(d)}
          {@const l = singoli(k)}
          <section aria-label={dataLunga(d)} class:presente={k === oggi} class:festivo={i >= 5}>
            <h2><span class="dato">{giornoBreve(d)}</span><span class="grande">{d.getDate()}</span></h2>
            <div class="schede-evento">
              {#each l as e (e.id)}
                <a href="#/evento/{e.id}" class="tinta-materia" style:--materia={materiaDi(app.meta, e.tag_id)?.color}>
                  <span class="mono riga"><span>{interoGiorno(e) ? t('Tutto il giorno') : ora(e.starts_at)}</span><span>{e.privato ? t('PRIVATO') : t('PUBBLICO')}</span></span>
                  <span class="dato">{riassunto(app.meta, e)}</span>
                  <span class="nome">{e.title}</span>
                </a>
              {:else}
                {#if !coperto(i)}<span class="libero">{t('Libero')}</span>{/if}
              {/each}
            </div>
          </section>
        {/each}
      </div>
    </div>

    {#if graficoAttivo}
      <section class="carico" aria-label={t('Plugin: carico della settimana')}>
        <div class="legenda">
          <span class="dato">{t('Plugin · Carico della settimana')}</span>
          <span class="chiavi"><span><i class="quadratino grande pub"></i>{t('Pubblici')}</span><span><i class="quadratino grande priv"></i>{t('Privati')}</span></span>
        </div>
        <Grafico {colonne} periodo="questa settimana" altezza={84} assi={false} />
      </section>
    {/if}
  {:else}
    {#if lineeSettimana.length}
      <div class="fascia-stretta">
        <div class="sigle" aria-hidden="true">{#each sett as d (chiave(d))}<span>{giornoBreve(d).toUpperCase()} {d.getDate()}</span>{/each}</div>
        <Fasce linee={lineeSettimana} collegate />
      </div>
    {/if}
    {#each sett as d, i (chiave(d))}
      {@const l = singoli(chiave(d))}
      <section class="giornata">
        <h2 class="dato occhiello"><span>{dataLunga(d)}</span><span>{(giorni.get(chiave(d)) ?? []).length}</span></h2>
        {#each l as e (e.id)}<RigaEvento evento={e} compatta />{:else}{#if !coperto(i)}<p class="vuoto stretto">{t('Libero')}</p>{/if}{/each}
      </section>
    {/each}
  {/if}
</div>

{#if stato.filtriAperti}
  <Filtri onclose={() => (stato.filtriAperti = false)} conta={(f) => nelPeriodo(filtra(app.eventi, f))} />
{/if}

<style>
  .calendario { --margine: 20px; gap: 14px; touch-action: pan-y; }
  .cima { display: flex; flex-direction: column; gap: 14px; }
  header { display: flex; align-items: flex-end; justify-content: space-between; gap: 8px; padding: 0 4px; }
  header.sett { flex-wrap: wrap; }
  .intestazione { display: flex; flex-wrap: wrap; align-items: baseline; column-gap: 10px; }
  h1 { font-size: clamp(46px, 15vw, 60px); line-height: .9; letter-spacing: -.01em; }
  .occhio { width: 100%; }
  h1.settimanale { font-size: clamp(38px, 11vw, 64px); line-height: .95; }
  h1 em { color: var(--inchiostro-2); }
  .anno { font-size: 13px; color: var(--inchiostro-2); }
  .frecce { display: flex; align-items: center; }
  .adesso { height: 34px; padding: 0 10px; border: 1px solid var(--filetto); font-size: 13px; }
  .barra { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 0 4px; }
  .viste > * { flex: none; min-height: 34px; font-size: 13px; }
  .viste > [aria-pressed='false'] { color: var(--inchiostro-2); }
  .filtra { display: flex; align-items: center; gap: 6px; min-height: 44px; padding: 0 4px; font-size: 13px; }
  .nuovo { display: none; }
  .mese { display: flex; flex-direction: column; }
  .sigle { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); font-family: var(--font-dati); font-size: 10px; letter-spacing: .06em; color: var(--attenuato); border-bottom: 1px solid var(--inchiostro); padding-bottom: 6px; text-align: center; }
  .griglia { display: flex; flex-direction: column; }
  /* Le linee stanno sopra le caselle, tra il numero del giorno e le barrette: il tocco passa sotto. */
  .riga-mese { position: relative; display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); }
  .linee { position: absolute; left: 0; right: 0; top: 32px; pointer-events: none; }
  .griglia button { min-height: 52px; border-bottom: 1px solid var(--filetto); padding: 5px 4px 4px; display: flex; flex-direction: column; align-items: center; gap: 4px; }
  .griglia .barre { margin-top: calc(var(--linee, 0) * 16px); }
  .fascia-settimana { min-width: 920px; padding: 0 0 8px; }
  .fascia-stretta { display: flex; flex-direction: column; gap: 6px; padding: 0 4px; }
  .griglia button[aria-pressed='true'] { background: var(--superficie); outline: 1px solid var(--inchiostro); outline-offset: -1px; }
  .griglia button:focus-visible { outline: 2px solid var(--accento); outline-offset: -2px; }
  .numero { font-size: 14px; line-height: 1; width: 24px; height: 24px; border-radius: 50%; display: flex; align-items: center; justify-content: center; }
  button[aria-pressed='true'] .numero, .griglia .presente .numero { font-weight: 600; }
  .griglia .presente .numero { background: var(--inchiostro); color: var(--sfondo); }
  .fuori .numero { color: var(--attenuato); }
  .barre { display: flex; flex-direction: column; gap: 2px; width: 70%; }
  .barre i { display: block; height: 3px; }
  .giornata { display: flex; flex-direction: column; padding: 4px 4px 0; }
  .titolo-giorno { display: flex; align-items: baseline; justify-content: space-between; gap: 10px; padding-bottom: 6px; border-bottom: 1px solid var(--inchiostro); }
  .titolo-giorno h2 { font-style: italic; font-size: 28px; line-height: 1.1; }
  .vuoto { padding: 18px 0; font-size: 14px; color: var(--attenuato); }
  .vuoto.stretto { padding: 8px 0; }

  @media (min-width: 900px) {
    .calendario { max-width: 720px; }
    .calendario.ampia { max-width: none; --margine: 36px; gap: 22px; }
    header, .barra, .giornata { padding-left: 0; padding-right: 0; }
    .cima { flex-direction: row; flex-wrap: wrap; align-items: flex-end; justify-content: space-between; gap: 16px 24px; border-bottom: 1px solid var(--inchiostro); padding-bottom: 16px; }
    .frecce { gap: 10px; }
    .frecce .tondo { width: 40px; height: 40px; border: 1px solid var(--filetto); }
    .adesso { height: 40px; padding: 0 14px; font-size: 13.5px; }
    /* Titolo a sinistra, comandi in fila a destra. */
    header { display: contents; }
    .intestazione { margin-right: auto; }
    .barra { flex-wrap: wrap; justify-content: flex-start; }
    .viste > * { min-height: 38px; padding: 0 14px; font-size: 13.5px; }
    .nuovo { display: inline-flex; min-height: 40px; margin-left: 6px; font-size: 14px; }
  }

  .scorrimento { overflow-x: auto; }
  .colonne { min-width: 920px; display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); border-left: 1px solid var(--filetto); }
  .colonne section { border-right: 1px solid var(--filetto); border-top: 3px solid transparent; min-height: 470px; display: flex; flex-direction: column; }
  .colonne section.presente { border-top-color: var(--inchiostro); background: var(--superficie); }
  .colonne h2 { padding: 12px 14px 10px; display: flex; align-items: baseline; gap: 8px; border-bottom: 1px solid var(--filetto); }
  .colonne h2 .dato { font-size: 11px; color: var(--attenuato); }
  .presente h2 .dato { color: var(--inchiostro); }
  .grande { font-size: 40px; line-height: 1; }
  .festivo .grande { color: var(--attenuato); }
  .schede-evento { padding: 10px; display: flex; flex-direction: column; gap: 10px; }
  .schede-evento a { display: flex; flex-direction: column; gap: 5px; padding: 10px 10px 12px; border: 1px solid var(--filetto); border-top: 3px solid var(--materia, var(--attenuato)); }
  .riga { display: flex; justify-content: space-between; gap: 4px; font-size: 11px; color: var(--inchiostro-2); }
  .schede-evento .dato { font-size: 10px; letter-spacing: .06em; }
  .nome { font-family: var(--font-titoli); font-size: 22px; line-height: 1.05; overflow-wrap: anywhere; }
  .libero { padding: 6px 4px; font-size: 13px; color: var(--attenuato); }
  .carico { display: flex; flex-direction: column; gap: 10px; }
  .legenda { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 8px; }
  .chiavi { display: flex; gap: 16px; font-size: 12.5px; color: var(--inchiostro-2); }
  .chiavi > span { display: flex; align-items: center; gap: 6px; }
  .pub { background: var(--accento); }
  .priv { background: var(--attenuato); }
</style>
