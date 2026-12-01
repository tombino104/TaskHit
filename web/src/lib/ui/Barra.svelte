<script lang="ts">
  import { t } from '../i18n';
  // Colonna laterale su schermi larghi: sezioni, materie visibili e utente. Si può comprimere alle sole icone.
  import Avatar from './Avatar.svelte';
  import Icona, { type NomeIcona } from './Icona.svelte';
  import { barraCompressa, ricordaBarra } from '../barra';
  import { ricaricaApp } from '../ricarica';
  import { app } from '../store.svelte';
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
        { id: 'inbox', icona: 'inbox', nome: t('Inbox'), pallino: Math.max(app.inbox.unread, app.inbox.to_approve), anche: ['approvazioni'] },
        ...(gruppiDiLavoro(app.meta).some((g) => !g.work!.closed) ? [{ id: 'lavori', icona: 'persone' as const, nome: t('Gruppi di lavoro') }] : []),
        { id: 'impostazioni', icona: 'ingranaggio', nome: t('Impostazioni'), anche: ['persone', 'materie', 'plugin'], stacca: true,
          pallino: app.utente?.role === 'rappresentante' ? app.meta?.pending : 0 },
      ]);
  const qui = (s: Sezione) => rotta.nome === s.id || !!s.anche?.includes(rotta.nome);
  /** Le pagine che si aprono dal profilo. */
  const nelProfilo = $derived(['profilo', 'aspetto', 'dispositivi', 'classe'].includes(rotta.nome));

  const tutte = $derived(app.meta?.tags.map((t) => t.id) ?? []);
  const visibile = (id: string) => !app.filtri.materie.length || app.filtri.materie.includes(id);
  const commutaMateria = (id: string) => (app.filtri.materie = spuntaMateria(app.filtri.materie, id, tutte));
  const gruppo = $derived(app.meta?.groups.find((g) => g.mine && g.kind === 'classe')?.name);
  const conMaterie = $derived((rotta.nome === 'calendario' || rotta.nome === 'oggi') && !!app.meta);

  let compressa = $state(barraCompressa());
  function commuta() {
    compressa = !compressa;
    ricordaBarra(compressa);
  }
</script>

<aside class:compressa>
  <div class="testa">
    {#if !compressa}<a href={admin ? '#/persone' : '#/oggi'} class="marchio">TaskHit</a>{/if}
    <div class="comandi">
      <button type="button" class="tondo ricarica" aria-label={t('Ricarica l’app')} title={t('Ricarica l’app')} onclick={ricaricaApp}><Icona nome="aggiorna" size={20} /></button>
      <button type="button" class="tondo comprimi" aria-label={compressa ? t('Espandi il menù') : t('Comprimi il menù')} title={compressa ? t('Espandi il menù') : t('Comprimi il menù')} onclick={commuta}><Icona nome={compressa ? 'espandi' : 'comprimi'} size={20} /></button>
    </div>
  </div>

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
    <fieldset>
      <legend class="dato">{t('Materie')}</legend>
      {#each app.meta.tags as t (t.id)}
        <label>
          <input type="checkbox" checked={visibile(t.id)} onchange={() => commutaMateria(t.id)} />
          <i class="quadratino grande" style:background={t.color}></i>{t.name}
        </label>
      {/each}
    </fieldset>
  {/if}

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

<style>
  aside { display: none; }
  @media (min-width: 900px) {
    aside { display: flex; flex-direction: column; gap: 28px; width: var(--barra); flex: none; height: 100dvh; position: sticky; top: 0; overflow-y: auto; padding: 28px 24px; border-right: 1px solid var(--filetto); }
  }
  .testa { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .comandi { display: flex; margin-right: -10px; }
  .testa .tondo, .filtrate { color: var(--attenuato); }
  .testa .tondo:hover, .filtrate:hover { color: var(--inchiostro); }
  .marchio { font-size: 34px; }
  nav { display: flex; flex-direction: column; }
  nav a { display: flex; align-items: center; gap: 12px; min-height: 40px; color: var(--inchiostro-2); border-bottom: 1px solid var(--filetto); }
  nav a[aria-current='page'] { color: var(--inchiostro); font-weight: 600; border-bottom-color: var(--inchiostro); }
  .etichetta:not(.nascosto) { flex: 1; min-width: 0; }
  /* Una sola riga spessa separa le impostazioni dalle pagine di tutti i giorni. */
  nav a:has(+ .divisore) { border-bottom: 0; }
  .divisore { height: 4px; margin: 16px 0 8px; background: var(--inchiostro); }
  legend { padding: 0 0 8px; }
  label { display: flex; align-items: center; gap: 10px; min-height: 34px; font-size: 14px; cursor: pointer; }
  label input { width: 16px; height: 16px; }
  .utente { margin-top: auto; display: flex; align-items: center; gap: 10px; padding-top: 14px; border-top: 1px solid var(--filetto); }
  .utente[aria-current='page'] { border-top-color: var(--inchiostro); }
  .utente[aria-current='page'] .nome { font-weight: 600; }
  .nome { font-size: 14px; font-weight: 500; }
  .utente .tenue { font-size: 12px; }
  /* Compressa: poco più larga delle icone. Il comando per espandere resta in cima, dove stava. */
  .compressa { padding-left: 14px; padding-right: 14px; align-items: stretch; }
  .compressa .testa, .compressa .comandi { flex-direction: column; align-items: center; justify-content: flex-start; gap: 4px; margin: 0; }
  .compressa .comprimi { order: -1; }
  .compressa nav a { position: relative; justify-content: center; min-height: 44px; }
  .compressa nav .pallino { position: absolute; top: 3px; right: -5px; }
  .compressa .filtrate { align-self: center; }
  .compressa .utente { justify-content: center; }
</style>
