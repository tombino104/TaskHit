<script lang="ts">
  import { t } from '../i18n';
  // Colonna laterale su schermi larghi: logo in cima, utente in fondo, in mezzo sezioni e filtri.
  // Si può comprimere alle sole icone. I filtri prendono lo spazio che resta e scorrono per conto loro.
  import { slide } from 'svelte/transition';
  import { DURATA, ridotte } from '../anima';
  import Avatar from './Avatar.svelte';
  import Crea from './Crea.svelte';
  import { gruppiPerAnnunci } from '../annunci';
  import { stato } from '../schermate/vistaCalendario.svelte';
  import Icona, { type NomeIcona } from './Icona.svelte';
  import { barraCompressa, filtriChiusi } from '../barra';
  import Spunte from './Spunte.svelte';
  import { frecce } from '../frecce';
  import { ricaricaApp } from '../ricarica';
  import { app, scegliFiltri } from '../store.svelte';
  import { note } from '../note/note.svelte';
  import { daApprovare } from '../note/cartelle';
  import { rotta } from '../router.svelte';
  import { filtriAttivi, NOMI_RUOLO, SENZA_FILTRI } from '../events';
  import { gruppiDiLavoro } from '../lavori';

  const admin = $derived(app.utente?.role === 'admin');
  type Sezione = { id: string; nome: string; icona: NomeIcona; pallino?: number; anche?: string[]; stacca?: boolean };
  /** Le proposte stanno dentro Inbox, e la gestione dentro Impostazioni. Il profilo è in fondo. */
  const sezioni = $derived<Sezione[]>(admin
    ? [
        { id: 'persone', icona: 'persone', nome: t('Persone'), pallino: app.meta?.pending },
        { id: 'backup', icona: 'archivio', nome: t('Backup') },
        { id: 'impostazioni', icona: 'ingranaggio', nome: t('Impostazioni'), anche: ['plugin'], stacca: true },
      ]
    : [
        { id: 'oggi', icona: 'oggi', nome: t('Oggi') },
        { id: 'calendario', icona: 'calendario', nome: t('Calendario') },
        { id: 'orario', icona: 'orologio', nome: t('Orario') },
        { id: 'note', icona: 'nota', nome: t('Note'), anche: ['nota'], pallino: note.classe.filter((n) => daApprovare(n, app.utente?.id ?? '')).length },
        { id: 'cerca', icona: 'cerca', nome: t('Cerca') },
        { id: 'inbox', icona: 'inbox', nome: t('Inbox'), pallino: Math.max(app.inbox.unread, app.inbox.to_approve) },
        ...(gruppiDiLavoro(app.meta).some((g) => !g.work!.closed) ? [{ id: 'lavori', icona: 'persone' as const, nome: t('Gruppi di lavoro') }] : []),
        { id: 'impostazioni', icona: 'ingranaggio', nome: t('Impostazioni classe'), anche: ['persone', 'classe', 'materie', 'plugin'], stacca: true,
          pallino: app.utente?.role === 'rappresentante' ? app.meta?.pending : 0 },
      ]);
  const qui = (s: Sezione) => rotta.nome === s.id || !!s.anche?.includes(rotta.nome);
  /** Le pagine che si aprono dal profilo. */
  const nelProfilo = $derived(['profilo', 'aspetto', 'notifiche', 'dispositivi'].includes(rotta.nome));

  const gruppo = $derived(app.meta?.groups.find((g) => g.mine && g.kind === 'classe')?.name);
  /** In tutte le pagine, così le voci non si spostano passando dall'una all'altra. */
  const conFiltri = $derived(!admin && !!app.meta);
  const attivi = $derived(filtriAttivi(app.filtri, app.meta));
  /** Materie e tipi si alternano nello stesso spazio. */
  let scheda = $state<'materie' | 'tipi'>('materie');
  const SCHEDE = [['materie', t('Materie')], ['tipi', t('Tipi')]] as const;
  const nascoste = $derived({
    materie: filtriAttivi({ ...SENZA_FILTRI, materie: app.filtri.materie }, app.meta),
    tipi: filtriAttivi({ ...SENZA_FILTRI, tipi: app.filtri.tipi }, app.meta),
  });

  /** Come il «+» del telefono: dal calendario l'evento nasce nel giorno scelto. */
  const nuovo = $derived(rotta.nome === 'calendario' && stato.giorno ? `nuovo/${stato.giorno}` : 'nuovo');
  const sceglie = $derived(gruppiPerAnnunci(app.utente, app.meta).length > 0);
  let crea = $state(false);

  let compressa = $state(barraCompressa.leggi());
  function commuta() {
    compressa = !compressa;
    barraCompressa.scrivi(compressa);
  }
  let chiusi = $state(filtriChiusi.leggi());
  function commutaElenco() {
    chiusi = !chiusi;
    filtriChiusi.scrivi(chiusi);
  }
</script>

<aside class:compressa class:distesa={conFiltri && !compressa}>
  <div class="testa">
    <a href={admin ? '#/persone' : '#/oggi'} class="casa" aria-label="TaskHit" title={compressa ? 'TaskHit' : undefined}>
      <span class="logo" aria-hidden="true">Th<i></i></span>
      {#if !compressa}<span class="marchio">TaskHit</span>{/if}
    </a>
    <div class="comandi">
      <button type="button" class="tondo ricarica" aria-label={t('Ricarica l’app')} title={t('Ricarica l’app')} onclick={ricaricaApp}><Icona nome="aggiorna" size={20} /></button>
      <button type="button" class="tondo comprimi" aria-label={compressa ? t('Espandi il menù') : t('Comprimi il menù')} title={compressa ? t('Espandi il menù') : t('Comprimi il menù')} onclick={commuta}><Icona nome={compressa ? 'espandi' : 'comprimi'} size={20} /></button>
    </div>
  </div>

  <div class="centro">
    {#if !admin}
      {#if sceglie}
        <button type="button" class="pulsante pieno crea" aria-haspopup="dialog" aria-label={t('Crea')} title={compressa ? t('Crea') : undefined} onclick={() => (crea = true)}><Icona nome="piu" size={18} spessore={1.8} />{#if !compressa}<span aria-hidden="true">{t('Crea')}</span>{/if}</button>
      {:else}
        <a href="#/{nuovo}" class="pulsante pieno crea" aria-label={t('Nuovo evento')} title={compressa ? t('Nuovo evento') : undefined}><Icona nome="piu" size={18} spessore={1.8} />{#if !compressa}<span aria-hidden="true">{t('Nuovo evento')}</span>{/if}</a>
      {/if}
    {/if}
    <nav aria-label={t('Sezioni')}>
      {#each sezioni as s (s.id)}
        {#if s.stacca}<span class="divisore" aria-hidden="true"></span>{/if}
        <a href="#/{s.id}" aria-current={qui(s) ? 'page' : undefined} title={compressa ? s.nome : undefined}>
          <Icona nome={s.icona} size={20} spessore={qui(s) ? 1.8 : 1.5} />
          <span class="etichetta" class:nascosto={compressa}>{s.nome}</span>
          {#if s.pallino}<span class="pallino"><span class="nascosto">{t('Da vedere:')} </span>{s.pallino}</span>{/if}
        </a>
      {/each}
    </nav>

    {#if conFiltri && compressa && attivi}
      <!-- Con il menù stretto i filtri non si vedono: si ricorda che qualcosa è nascosto. -->
      <button type="button" class="tondo filtrate" aria-label={t('Alcuni eventi sono nascosti: espandi il menù')} title={t('Alcuni eventi sono nascosti: espandi il menù')} onclick={commuta}><Icona nome="filtro" size={20} /></button>
    {/if}

    {#if conFiltri && !compressa}
      <div class="filtri" class:chiusi>
        <div class="intesta">
          <div role="tablist" {@attach frecce} aria-label={t('Filtri')} class="linguette">
            {#each SCHEDE as [id, nome] (id)}
              <button type="button" role="tab" class="dato" id="scheda-{id}" aria-selected={scheda === id} aria-controls="elenco-filtri"
                onclick={() => { scheda = id; if (chiusi) commutaElenco(); }}>{nome}{#if nascoste[id]}<span class="quante" aria-label={t('{n} nascoste', { n: nascoste[id] })}>−{nascoste[id]}</span>{/if}</button>
            {/each}
          </div>
          <button type="button" class="verso" aria-expanded={!chiusi} aria-controls="elenco-filtri" aria-label={t('Filtri')} onclick={commutaElenco}><Icona nome="giu" size={16} /></button>
        </div>
        <div class="corpo" id="elenco-filtri" role="tabpanel" aria-labelledby="scheda-{scheda}" hidden={chiusi}>
          {#if !chiusi}
            <div class="lista">
              {#key scheda}<Spunte quali={scheda} />{/key}
            </div>
          {/if}
        </div>
        {#if attivi}<button type="button" class="collegamento tutto" onclick={() => scegliFiltri(SENZA_FILTRI)}>{t('Mostra tutto')}</button>{/if}
      </div>
    {/if}
  </div>

  {#if app.utente}
    <a href="#/profilo" class="utente" aria-label="{t('Profilo')}: {app.utente.display_name}" title={compressa ? app.utente.display_name : undefined} aria-current={nelProfilo ? 'page' : undefined}>
      <Avatar nome={app.utente.display_name} persona={app.utente.id} />
      {#if !compressa}
        <span class="voce">
          <span class="nome">{app.utente.display_name}</span>
          <span class="tenue">{NOMI_RUOLO[app.utente.role]}{gruppo ? ` · ${gruppo}` : ''}</span>
        </span>
      {/if}
    </a>
  {/if}
</aside>

{#if crea}<Crea percorso={nuovo} onclose={() => (crea = false)} />{/if}

<style>
  aside { display: none; }
  /* Tre righe: le due esterne sono uguali, così ciò che sta in mezzo è centrato in altezza. */
  @media (min-width: 900px) {
    aside { display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: 1fr auto 1fr; gap: 24px; width: var(--barra); flex: none; height: 100dvh; position: sticky; top: 0; overflow-y: auto; padding: 28px 24px; border-right: 1px solid var(--filetto); }
  }
  /* La testa rispecchia il profilo in fondo: un cerchio, un nome e la barretta. */
  .testa { align-self: start; display: flex; align-items: center; justify-content: space-between; gap: 8px; padding-bottom: 14px; border-bottom: 1px solid var(--filetto); }
  .casa { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .logo { flex: none; display: inline-flex; align-items: baseline; justify-content: center; width: 36px; height: 36px; border-radius: 50%; background: var(--accento-tenue); color: var(--inchiostro); font: italic 20px/36px var(--font-titoli); }
  .logo i { width: 4px; height: 4px; margin-left: 1px; border-radius: 50%; background: var(--accento); }
  .marchio { font-size: var(--t-3xl); }
  .comandi { display: flex; margin: -4px -10px -4px 0; }
  .comandi .tondo { width: 40px; }
  .testa .tondo, .filtrate { color: var(--attenuato); }
  .testa .tondo:hover, .filtrate:hover { color: var(--inchiostro); }
  .centro { display: flex; flex-direction: column; gap: 24px; }
  .crea { width: 100%; min-height: 44px; }
  .compressa .crea { width: 44px; align-self: center; padding: 0; }
  nav { display: flex; flex-direction: column; }
  nav a { display: flex; align-items: center; gap: 12px; min-height: 40px; color: var(--inchiostro-2); border-bottom: 1px solid var(--filetto); }
  nav a[aria-current='page'] { color: var(--inchiostro); font-weight: 600; border-bottom-color: var(--inchiostro); }
  .etichetta:not(.nascosto) { flex: 1; min-width: 0; }
  /* Una sola riga spessa separa le impostazioni dalle pagine di tutti i giorni. */
  nav a:has(+ .divisore) { border-bottom: 0; }
  .divisore { height: 4px; margin: 16px 0 8px; background: var(--inchiostro); }
  /* Con i filtri la colonna si distende: sezioni in alto, profilo in fondo e in mezzo l'elenco, che scorre. */
  @media (min-width: 900px) {
    aside.distesa { display: flex; flex-direction: column; }
  }
  .distesa .testa, .distesa .utente { align-self: stretch; }
  .distesa .centro { flex: 1 0 auto; }
  .filtri { flex: 1 0 auto; display: flex; flex-direction: column; }
  .filtri.chiusi { flex-grow: 0; }
  .intesta { display: flex; align-items: center; justify-content: space-between; gap: 8px; border-bottom: 1px solid var(--filetto); }
  .linguette { display: flex; gap: 16px; }
  .linguette button { display: flex; align-items: center; gap: 4px; min-height: 36px; margin-bottom: -1px; border-bottom: 2px solid transparent; }
  .linguette [aria-selected='true'] { color: var(--inchiostro); border-bottom-color: var(--inchiostro); }
  .linguette button:hover, .verso:hover { color: var(--inchiostro); }
  .verso { display: inline-flex; align-items: center; justify-content: flex-end; width: 36px; min-height: 36px; color: var(--attenuato); }
  .verso[aria-expanded='false'] { transform: rotate(-90deg); justify-content: center; }
  /* L'elenco sta dentro il riquadro senza allungarlo: così non spinge fuori il profilo. */
  .corpo { flex: 1 0 128px; position: relative; }
  .corpo[hidden] { display: none; }
  .lista { position: absolute; inset: 0; overflow-y: auto; overscroll-behavior: contain; padding-top: 4px; --riga: 32px; --bordo: 0; --misura: var(--t-m); --casella: 16px; }
  .tutto { align-self: flex-start; min-height: 32px; }
  @media (prefers-reduced-motion: no-preference) {
    aside { transition: width .24s ease, padding .24s ease; }
    .verso { transition: transform .22s ease; }
  }
  aside { overflow-x: hidden; }
  .etichetta, .marchio { white-space: nowrap; }
  .utente { align-self: end; display: flex; align-items: center; gap: 8px; padding-top: 14px; border-top: 1px solid var(--filetto); }
  .utente[aria-current='page'] { border-top-color: var(--inchiostro); }
  .utente[aria-current='page'] .nome { font-weight: 600; }
  .nome { font-size: var(--t-m); font-weight: 500; }
  .utente .tenue { font-size: var(--t-s); }
  /* Compressa: poco più larga delle icone. Logo, barretta e poi il comando per espandere. */
  .compressa { padding-left: 14px; padding-right: 14px; }
  .compressa .testa { flex-direction: column; justify-content: flex-start; gap: 8px; padding: 0; border: 0; }
  .compressa .casa { align-self: stretch; justify-content: center; padding-bottom: 14px; border-bottom: 1px solid var(--filetto); }
  .compressa .comandi { flex-direction: column; align-items: center; gap: 4px; margin: 0; }
  .compressa .comandi .tondo { width: 44px; }
  .compressa .comprimi { order: -1; }
  .compressa nav a { position: relative; justify-content: center; min-height: 44px; }
  .compressa nav .pallino { position: absolute; top: 3px; right: -5px; }
  .compressa .filtrate { align-self: center; }
  .compressa .utente { justify-content: center; }
  /* Sugli schermi bassi si stringe, perché il profilo in fondo resti in vista. */
  @media (min-width: 900px) and (max-height: 920px) {
    aside { gap: 16px; padding-top: 20px; padding-bottom: 16px; }
    .centro { gap: 16px; }
    nav a { min-height: 36px; }
    .divisore { margin: 8px 0 4px; }
    .lista { --riga: 28px; }
  }
</style>
