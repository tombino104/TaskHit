<script lang="ts">
  import { t } from '../i18n';
  // Colonna laterale su schermi larghi: sezioni, materie visibili e utente.
  import Avatar from './Avatar.svelte';
  import Icona from './Icona.svelte';
  import { ricaricaApp } from '../ricarica';
  import { app } from '../store.svelte';
  import { rotta } from '../router.svelte';
  import { NOMI_RUOLO, spuntaMateria } from '../events';
  import { gruppiDiLavoro } from '../lavori';

  const admin = $derived(app.utente?.role === 'admin');
  type Sezione = { id: string; nome: string; pallino?: number; anche?: string[]; stacca?: boolean };
  /** Le proposte stanno dentro Inbox, e la gestione dentro Impostazioni. Il profilo è in fondo. */
  const sezioni = $derived<Sezione[]>(admin
    ? [
        { id: 'persone', nome: t('Persone'), pallino: app.meta?.pending },
        { id: 'backup', nome: t('Backup') },
        { id: 'impostazioni', nome: t('Impostazioni'), anche: ['plugin'], stacca: true },
      ]
    : [
        { id: 'oggi', nome: t('Oggi') },
        { id: 'calendario', nome: t('Calendario') },
        { id: 'inbox', nome: t('Inbox'), pallino: Math.max(app.inbox.unread, app.inbox.to_approve), anche: ['approvazioni'] },
        ...(gruppiDiLavoro(app.meta).some((g) => !g.work!.closed) ? [{ id: 'lavori', nome: t('Gruppi di lavoro') }] : []),
        { id: 'impostazioni', nome: t('Impostazioni'), anche: ['persone', 'materie', 'plugin'], stacca: true,
          pallino: app.utente?.role === 'rappresentante' ? app.meta?.pending : 0 },
      ]);
  const qui = (s: Sezione) => rotta.nome === s.id || !!s.anche?.includes(rotta.nome);
  /** Le pagine che si aprono dal profilo. */
  const nelProfilo = $derived(['profilo', 'aspetto', 'dispositivi', 'classe'].includes(rotta.nome));

  const tutte = $derived(app.meta?.tags.map((t) => t.id) ?? []);
  const visibile = (id: string) => !app.filtri.materie.length || app.filtri.materie.includes(id);
  const commutaMateria = (id: string) => (app.filtri.materie = spuntaMateria(app.filtri.materie, id, tutte));
  const gruppo = $derived(app.meta?.groups.find((g) => g.mine && g.kind === 'classe')?.name);
</script>

<aside>
  <div class="testa">
    <a href={admin ? '#/persone' : '#/oggi'} class="marchio">TaskHit</a>
    <button type="button" class="tondo" aria-label={t('Ricarica l’app')} title={t('Ricarica l’app')} onclick={ricaricaApp}><Icona nome="aggiorna" size={20} /></button>
  </div>

  <nav aria-label={t('Sezioni')}>
    {#each sezioni as s (s.id)}
      {#if s.stacca}<span class="divisore" aria-hidden="true"></span>{/if}
      <a href="#/{s.id}" aria-current={qui(s) ? 'page' : undefined}>
        {s.nome}
        {#if s.pallino}<span class="pallino"><span class="nascosto">{t('Da vedere:')} </span>{s.pallino}</span>{/if}
      </a>
    {/each}
  </nav>

  {#if (rotta.nome === 'calendario' || rotta.nome === 'oggi') && app.meta}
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
    <a href="#/profilo" class="utente" aria-label="{t('Profilo')}: {app.utente.display_name}" aria-current={nelProfilo ? 'page' : undefined}>
      <Avatar nome={app.utente.display_name} persona={app.utente.id} />
      <span class="voce">
        <span class="nome">{app.utente.display_name}</span>
        <span class="tenue">{NOMI_RUOLO[app.utente.role]}{gruppo ? ` · ${gruppo}` : ''}</span>
      </span>
    </a>
  {/if}
</aside>

<style>
  aside { display: none; }
  @media (min-width: 900px) {
    aside { display: flex; flex-direction: column; gap: 28px; width: 270px; flex: none; height: 100dvh; position: sticky; top: 0; overflow-y: auto; padding: 28px 24px; border-right: 1px solid var(--filetto); }
  }
  .testa { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .testa .tondo { margin-right: -10px; color: var(--attenuato); }
  .testa .tondo:hover { color: var(--inchiostro); }
  .marchio { font-size: 34px; }
  nav { display: flex; flex-direction: column; }
  nav a { display: flex; align-items: center; justify-content: space-between; min-height: 40px; color: var(--inchiostro-2); border-bottom: 1px solid var(--filetto); }
  nav a[aria-current='page'] { color: var(--inchiostro); font-weight: 600; border-bottom-color: var(--inchiostro); }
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
</style>
