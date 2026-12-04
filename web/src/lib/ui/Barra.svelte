<script lang="ts">
  import { t } from '../i18n';
  // Colonna laterale su schermi larghi: logo in cima, utente in fondo, sezioni e materie visibili al centro.
  // Si può comprimere alle sole icone, e l'elenco delle materie si può chiudere.
  import { slide } from 'svelte/transition';
  import { DURATA, ridotte } from '../anima';
  import Avatar from './Avatar.svelte';
  import Crea from './Crea.svelte';
  import { gruppiPerAnnunci } from '../annunci';
  import { stato } from '../schermate/vistaCalendario.svelte';
  import Icona, { type NomeIcona } from './Icona.svelte';
  import { barraCompressa, materieChiuse } from '../barra';
  import { ricaricaApp } from '../ricarica';
  import { app } from '../store.svelte';
  import { note } from '../note/note.svelte';
  import { daApprovare } from '../note/cartelle';
  import { rotta } from '../router.svelte';
  import { NOMI_RUOLO, spuntaMateria } from '../events';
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

  const tutte = $derived(app.meta?.tags.map((t) => t.id) ?? []);
  const visibile = (id: string) => !app.filtri.materie.length || app.filtri.materie.includes(id);
  const commutaMateria = (id: string) => (app.filtri.materie = spuntaMateria(app.filtri.materie, id, tutte));
  const gruppo = $derived(app.meta?.groups.find((g) => g.mine && g.kind === 'classe')?.name);
  /** In tutte le pagine, così le voci centrate non si spostano passando dall'una all'altra. */
  const conMaterie = $derived(!admin && !!app.meta);
  const quanteVisibili = $derived(tutte.filter(visibile).length);

  /** Come il «+» del telefono: dal calendario l'evento nasce nel giorno scelto. */
  const nuovo = $derived(rotta.nome === 'calendario' && stato.giorno ? `nuovo/${stato.giorno}` : 'nuovo');
  const sceglie = $derived(gruppiPerAnnunci(app.utente, app.meta).length > 0);
  let crea = $state(false);

  let compressa = $state(barraCompressa.leggi());
  function commuta() {
    compressa = !compressa;
    barraCompressa.scrivi(compressa);
  }
  let chiuse = $state(materieChiuse.leggi());
  function commutaElenco() {
    chiuse = !chiuse;
    materieChiuse.scrivi(chiuse);
  }
</script>

<aside class:compressa>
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

    {#if conMaterie && compressa && app.filtri.materie.length}
      <!-- Con il menù stretto le materie non si vedono: si ricorda che alcune sono nascoste. -->
      <button type="button" class="tondo filtrate" aria-label={t('Alcune materie sono nascoste: espandi il menù')} title={t('Alcune materie sono nascoste: espandi il menù')} onclick={commuta}><Icona nome="filtro" size={20} /></button>
    {/if}

    {#if conMaterie && !compressa && app.meta}
      <div class="materie">
        <button type="button" class="intesta dato" aria-expanded={!chiuse} aria-controls="elenco-materie" onclick={commutaElenco}>
          <span>{t('Materie')}</span>
          {#if app.filtri.materie.length}<span class="quante">{quanteVisibili}/{tutte.length}</span>{/if}
          <span class="verso" aria-hidden="true"><Icona nome="giu" size={16} /></span>
        </button>
        <div id="elenco-materie">
          {#if !chiuse}
            <div transition:slide={{ duration: ridotte() ? 0 : DURATA }}>
            <fieldset>
              <legend class="nascosto">{t('Materie')}</legend>
              {#each app.meta.tags as t (t.id)}
                <label>
                  <input type="checkbox" checked={visibile(t.id)} onchange={() => commutaMateria(t.id)} />
                  <i class="quadratino grande" style:background={t.color}></i>{t.name}
                </label>
              {/each}
            </fieldset>
            </div>
          {/if}
        </div>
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
  .intesta { display: flex; align-items: center; gap: 8px; width: 100%; min-height: 32px; }
  .intesta:hover { color: var(--inchiostro); }
  .verso { display: inline-flex; margin-left: auto; }
  .intesta[aria-expanded='false'] .verso { transform: rotate(-90deg); }
  @media (prefers-reduced-motion: no-preference) {
    aside { transition: width .24s ease, padding .24s ease; }
    .verso { transition: transform .22s ease; }
  }
  aside { overflow-x: hidden; }
  .etichetta, .marchio { white-space: nowrap; }
  label { display: flex; align-items: center; gap: 8px; min-height: 34px; font-size: var(--t-m); cursor: pointer; }
  label input { width: 16px; height: 16px; }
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
    label { min-height: 30px; }
  }
</style>
