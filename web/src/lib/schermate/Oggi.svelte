<script lang="ts">
  import { t } from '../i18n';
  import Icona from '../ui/Icona.svelte';
  import RigaEvento from '../ui/RigaEvento.svelte';
  import Fasce from '../ui/Fasce.svelte';
  import Sblocco from '../ui/Sblocco.svelte';
  import TurniAperti from '../ui/TurniAperti.svelte';
  import Grafico from '../ui/Grafico.svelte';
  import { app, scegliProssimi, scegliSotto } from '../store.svelte';
  import { fasce, filtra, filtriAttivi, fraseOggi, giorniACasa, parti, perGiorno, pesaNelGrafico } from '../events';
  import { stato } from './vistaCalendario.svelte';
  import InvitoNotifiche from '../ui/InvitoNotifiche.svelte';
  import { chiave, giornoBreve, maiuscola, mese, nomeGiorno, numeroSettimana, piuGiorni, settimana, dataLunga, daChiave } from '../dates';
  import { orologio } from '../orologio.svelte';
  import { chatDisponibili, nonLettiInChat } from '../chat';

  const adesso = $derived(orologio.adesso);
  const oggi = $derived(chiave(adesso));
  const visibili = $derived(filtra(app.eventi, app.filtri));
  const giorni = $derived(perGiorno(visibili));
  const diOggi = $derived(giorni.get(oggi) ?? []);
  const casa = $derived(giorniACasa(visibili, app.meta));
  const LINEE = 4;
  const linee = $derived(fasce(visibili, settimana(adesso).map(chiave)));
  const righe = $derived(Math.min(LINEE, linee.reduce((n, f) => Math.max(n, f.riga + 1), 0)));
  const dopo = $derived([...giorni.keys()].filter((k) => k > oggi).sort());
  // Sul telefono bastano due giorni, e solo se oggi non c'è niente; sul computer c'è posto per più giorni.
  const prossimi = $derived(dopo.slice(0, 6));

  // --- Solo computer: lo spazio a sinistra si riempie con orario, grafico e materie di domani ---
  const sett = $derived(settimana(adesso));
  const graficoAttivo = $derived(!!app.meta?.plugins.grafico.user && !!app.meta.plugins.grafico.instance);
  const colonne = $derived(sett.map((d) => {
    const l = (giorni.get(chiave(d)) ?? []).filter((e) => pesaNelGrafico(app.meta, e));
    return { etichetta: giornoBreve(d), nome: dataLunga(d), oggi: chiave(d) === oggi, ...parti(app.meta, l) };
  }));
  const materie = $derived(app.meta?.tags.filter((m) => !m.mia) ?? []);
  /** Le lezioni di un giorno (lunedì = 0): una per ora, con l'aula se c'è. */
  function lezioni(giorno: number) {
    return (app.orario?.rows ?? []).flatMap((r) => {
      const [id = '', ...aula] = (r.cells[giorno] ?? '').split('|');
      const m = materie.find((x) => x.id === id);
      return m ? [{ ora: r.label, quando: r.time, nome: m.name, colore: m.color, aula: aula.join('|') }] : [];
    });
  }
  const indiceOggi = $derived((adesso.getDay() + 6) % 7);
  const lezioniOggi = $derived(indiceOggi < 6 ? lezioni(indiceOggi) : []);
  /** Il prossimo giorno di scuola con lezioni: di solito domani, il lunedì dopo il fine settimana. */
  const prossimoGiorno = $derived.by(() => {
    for (let i = 1; i <= 7; i++) {
      const d = piuGiorni(adesso, i), idx = (d.getDay() + 6) % 7;
      if (idx < 6 && lezioni(idx).length) return { i, d, idx };
    }
    return null;
  });
  const materieDopo = $derived.by(() => {
    if (!prossimoGiorno) return [];
    const viste = new Map<string, { nome: string; colore: string }>();
    for (const l of lezioni(prossimoGiorno.idx)) viste.set(l.nome, { nome: l.nome, colore: l.colore });
    return [...viste.values()];
  });
  // Sul telefono la chat dei rappresentanti si apre dall'icona in alto, accanto a cerca e orario.
  const chats = $derived(chatDisponibili(app.inbox));
  const nuoviInChat = $derived(nonLettiInChat(app.inbox));
  const classe = $derived(app.meta?.groups.find((g) => g.mine && g.kind === 'classe')?.name);
  const testata = $derived(
    [classe ?? app.meta?.settings.instance_name, app.meta?.settings.school_year && t('A.S. {anno}', { anno: app.meta.settings.school_year })].filter(Boolean).join(' · '),
  );
</script>

<div class="schermata con-menu oggi" class:sotto={app.eventiSotto}>
  <div class="sinistra">
  <header>
    <div class="alto">
      <span class="marchio">TaskHit</span>
      <div class="azioni">
        {#if chats.length}
          <a href="#/chat{chats.length === 1 ? `/${chats[0]!.group_id}` : ''}" class="tondo verso-chat"
             aria-label="{t('Chat rappresentanti')}{nuoviInChat ? `, ${nuoviInChat === 1 ? t('1 messaggio nuovo') : t('{n} messaggi nuovi', { n: nuoviInChat })}` : ''}">
            <Icona nome="chat" />{#if nuoviInChat}<span class="conta" aria-hidden="true">{nuoviInChat > 99 ? '99+' : nuoviInChat}</span>{/if}
          </a>
        {/if}
        <a href="#/cerca" class="tondo" aria-label={t('Cerca')}><Icona nome="cerca" /></a>
        <a href="#/orario" class="tondo" aria-label={t('Orario')}><Icona nome="orologio" /></a>
      </div>
    </div>
    <div class="dato striscia">
      <span>{testata || t('Calendario')}</span>
      <span>{t('Settimana {n}', { n: numeroSettimana(adesso) })}</span>
    </div>
  </header>

  <section class="apertura">
    <h1>{maiuscola(nomeGiorno(adesso))}</h1>
    <p class="data">{adesso.getDate()} {mese(adesso)}</p>
    <p class="frase">{fraseOggi(visibili, app.meta, adesso)}</p>
    <!-- I filtri restano nell'account: qui si ricorda che qualcosa non si vede. -->
    {#if filtriAttivi(app.filtri, app.meta)}
      <a href="#/calendario" class="collegamento nascosti" onclick={() => (stato.filtriAperti = true)}><Icona nome="filtro" size={16} />{t('Alcuni eventi sono nascosti dai filtri')}</a>
    {/if}
  </section>

  <div class="striscia-settimana" style:--linee={righe}>
  <ul class="settimana" aria-label={t('Settimana')}>
    {#each settimana(adesso) as d, i (i)}
      {@const k = chiave(d)}
      {@const del = giorni.get(k) ?? []}
      <li>
        <a href="#/calendario/{k}" class:presente={k === oggi} class:festivo={i >= 5} class:casa={casa.has(k)} aria-current={k === oggi ? 'date' : undefined}
           aria-label="{dataLunga(d)}{del.length ? `, ${del.length === 1 ? t('1 evento') : t('{n} eventi', { n: del.length })}` : ''}">
          <span class="sigla">{giornoBreve(d).toUpperCase()}</span>
          <span class="numero">{d.getDate()}</span>
        </a>
      </li>
    {/each}
  </ul>
  {#if righe}<div class="linee"><Fasce {linee} massimo={LINEE} /></div>{/if}
  </div>

  <div class="pannello solo-pc">
    {#if lezioniOggi.length}
      <section aria-label={t('Orario di oggi')}>
        <h2 class="dato occhiello"><span>{t('Orario di oggi')}</span><a href="#/orario">{t('Tutto l’orario')}</a></h2>
        <ul class="lezioni">
          {#each lezioniOggi as l, i (i)}
            <li><span class="mono ora">{l.quando || l.ora}</span><i class="quadratino" style:background={l.colore}></i><span class="nome">{l.nome}</span>{#if l.aula}<span class="tenue aula">{l.aula}</span>{/if}</li>
          {/each}
        </ul>
      </section>
    {/if}
    {#if graficoAttivo}
      <section aria-label={t('Plugin: carico della settimana')}>
        <h2 class="dato occhiello"><span>{t('Plugin · Carico della settimana')}</span></h2>
        <Grafico {colonne} periodo="questa settimana" altezza={96} assi={false} blocchi={app.grafico === 'blocchi'} />
      </section>
    {/if}
    {#if prossimoGiorno && materieDopo.length}
      <section aria-label={prossimoGiorno.i === 1 ? t('Materie di domani') : t('Materie di {giorno}', { giorno: nomeGiorno(prossimoGiorno.d) })}>
        <h2 class="dato occhiello"><span>{prossimoGiorno.i === 1 ? t('Materie di domani') : t('Materie di {giorno}', { giorno: nomeGiorno(prossimoGiorno.d) })}</span></h2>
        <ul class="materie">
          {#each materieDopo as m (m.nome)}<li><i class="quadratino" style:background={m.colore}></i>{m.nome}</li>{/each}
        </ul>
      </section>
    {/if}
  </div>
  </div>

  <div class="destra">
  <div class="scorre">
  <TurniAperti />

  <Sblocco />
  <InvitoNotifiche />

  <section aria-label={t('Oggi')} class="lista">
    <h2 class="dato occhiello"><span>{t('Oggi')}</span><span>{diOggi.length}</span></h2>
    {#each diOggi as e (e.id)}
      <RigaEvento evento={e} />
    {:else}
      <p class="vuoto">{t('Giornata libera. Nessun evento.')}</p>
    {/each}
  </section>

  <div class="scelte" class:solo-pc={!dopo.length}>
    {#if dopo.length}
      <button type="button" class="collegamento" aria-expanded={app.prossimi} onclick={() => scegliProssimi(!app.prossimi)}>
        {app.prossimi ? t('Nascondi i giorni dopo oggi') : t('Mostra i giorni dopo oggi')}
      </button>
    {/if}
    <!-- Sul telefono gli eventi sono già sotto. -->
    <button type="button" class="collegamento solo-pc" onclick={() => scegliSotto(!app.eventiSotto)}>
      {app.eventiSotto ? t('Metti gli eventi di lato') : t('Metti gli eventi sotto')}
    </button>
  </div>

  {#each app.prossimi ? prossimi : [] as k, n (k)}
    <!-- Sul telefono solo i primi due giorni e solo se oggi è libero. -->
    <div class="futuro" class:solo-pc={!!diOggi.length || n >= 2}>
      <section class="lista">
        <h2 class="dato occhiello"><span>{dataLunga(daChiave(k))}</span><span>{giorni.get(k)!.length}</span></h2>
        {#each giorni.get(k)! as e (e.id)}<RigaEvento evento={e} />{/each}
      </section>
    </div>
  {/each}
  </div>
  </div>
</div>

<style>
  .nascosti { gap: 8px; }
  header { display: flex; flex-direction: column; gap: 8px; }
  .alto { display: flex; align-items: center; justify-content: space-between; }
  .azioni { display: flex; align-items: center; gap: 4px; }
  .verso-chat { position: relative; }
  .verso-chat .conta { position: absolute; top: 4px; right: 2px; min-width: 16px; height: 16px; padding: 0 4px; border-radius: 8px; background: var(--accento); color: var(--su-accento); font-size: var(--t-xs); font-weight: 600; display: flex; align-items: center; justify-content: center; }
  .striscia { display: flex; justify-content: space-between; gap: 12px; border-top: 1px solid var(--inchiostro); border-bottom: 1px solid var(--filetto); padding: 6px 0; }
  .apertura { display: flex; flex-direction: column; gap: 6px; }
  h1 { font-size: clamp(62px, 20vw, 78px); line-height: .88; letter-spacing: -.015em; }
  .data { font-family: var(--font-titoli); font-style: italic; font-size: var(--t-4xl); line-height: 1; color: var(--inchiostro-2); }
  .frase { margin-top: 8px; color: var(--inchiostro-2); text-wrap: pretty; }
  .settimana { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); border-top: 1px solid var(--filetto); border-bottom: 1px solid var(--filetto); padding: 10px 0; margin: 0; }
  /* Le linee stanno sotto i numeri, dentro le caselle: il tocco passa sotto. */
  .striscia-settimana { position: relative; }
  .linee { position: absolute; left: 0; right: 0; top: 64px; pointer-events: none; }
  .settimana a { display: flex; flex-direction: column; align-items: center; gap: 4px; min-height: 44px; padding-bottom: calc(var(--linee) * 5px + 4px); }
  .sigla { font-family: var(--font-dati); font-size: var(--t-xs); color: var(--attenuato); }
  .numero { font-size: var(--t-l); width: 32px; height: 32px; border-radius: 50%; display: flex; align-items: center; justify-content: center; }
  .festivo { color: var(--attenuato); }
  .settimana a.casa { background: color-mix(in srgb, var(--accento) 11%, transparent); }
  /* Sul fondo tinto il grigio tenue non si legge abbastanza. */
  .settimana a.casa .sigla, .settimana a.casa:not(.presente) .numero { color: var(--inchiostro-2); }
  .presente .sigla { color: var(--inchiostro); font-weight: 500; }
  .presente .numero { background: var(--inchiostro); color: var(--sfondo); font-weight: 600; }
  .lista { display: flex; flex-direction: column; }
  h2.occhiello { padding-bottom: 4px; }
  .vuoto { padding: 18px 0; font-size: var(--t-m); color: var(--attenuato); }
  .sinistra, .destra, .scorre, .futuro { display: contents; }
  .scelte { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 8px 24px; margin: 8px 0; }
  .solo-pc { display: none; }
  .pannello section { display: flex; flex-direction: column; gap: 8px; }
  .occhiello a { color: var(--inchiostro-2); }
  .lezioni, .materie { list-style: none; margin: 0; padding: 0; }
  .lezioni li { display: flex; align-items: center; gap: 10px; min-height: 36px; border-bottom: 1px solid var(--filetto); font-size: var(--t-m); }
  .lezioni .ora { width: 48px; font-size: var(--t-xs); color: var(--attenuato); }
  .lezioni .nome { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .lezioni .aula { font-size: var(--t-s); }
  .materie { display: flex; flex-wrap: wrap; gap: 8px; }
  .materie li { display: inline-flex; align-items: center; gap: 8px; min-height: 36px; padding: 0 12px; border: 1px solid var(--filetto); font-size: var(--t-m); }
  .quadratino { width: 9px; height: 9px; flex: none; display: inline-block; }
  @media (min-width: 900px) {
    .alto { display: none; }
    /* Due colonne: a sinistra la giornata e gli strumenti, a destra gli eventi (anche quelli dei giorni dopo). */
    .schermata.oggi:not(.sotto) { max-width: 1180px; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); column-gap: 48px; align-items: stretch; }
    .oggi:not(.sotto) .sinistra { display: flex; flex-direction: column; gap: 16px; min-width: 0; }
    /* L'elenco degli eventi è alto quanto la colonna di sinistra (giornata, plugin, materie) e scorre dentro, senza mostrare la barra: il resto della pagina non si allunga. */
    .oggi:not(.sotto) .destra { display: block; position: relative; min-width: 0; min-height: 420px; }
    .oggi:not(.sotto) .scorre { display: flex; flex-direction: column; gap: 16px; position: absolute; inset: 0; overflow-y: auto; overscroll-behavior: contain; scrollbar-width: none; }
    .futuro { display: block; }
    .solo-pc { display: flex; flex-direction: column; }
    .futuro.solo-pc { display: block; }
    .scelte.solo-pc, .scelte button { display: flex; flex-direction: row; align-items: center; }
    .pannello { gap: 24px; padding-top: 8px; }
  }
</style>
