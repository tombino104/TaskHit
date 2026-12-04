<script lang="ts">
  import { t } from '../i18n';
  // Navigazione principale: barra in basso sul telefono.
  import Icona, { type NomeIcona } from './Icona.svelte';
  import Avatar from './Avatar.svelte';
  import Crea from './Crea.svelte';
  import { gruppiPerAnnunci } from '../annunci';
  import { app } from '../store.svelte';
  import { rotta } from '../router.svelte';
  import { stato } from '../schermate/vistaCalendario.svelte';

  type Voce = { id: string; nome: string; icona: NomeIcona };
  const admin = $derived(app.utente?.role === 'admin');
  /** Dal calendario l'evento nuovo nasce nel giorno selezionato; dalle altre pagine, oggi. */
  const nuovo = $derived(rotta.nome === 'calendario' && stato.giorno ? `nuovo/${stato.giorno}` : 'nuovo');
  /** Nelle note il «+» crea una nota, nella cartella aperta. */
  const notaNuova = $derived(rotta.nome === 'note' ? `nota/nuova${rotta.arg ? `~${encodeURIComponent(rotta.arg)}` : ''}` : '');
  /** Chi può anche scrivere annunci prima sceglie cosa creare; per gli altri il «+» apre subito l'evento. */
  const sceglie = $derived(gruppiPerAnnunci(app.utente, app.meta).length > 0);
  let crea = $state(false);
  const gestione: Voce[] = [
    { id: 'persone', nome: t('Persone'), icona: 'profilo' },
    { id: 'backup', nome: t('Backup'), icona: 'aggiorna' },
    { id: 'profilo', nome: t('Profilo'), icona: 'info' },
  ];
  const voci: Voce[] = [
    { id: 'oggi', nome: t('Oggi'), icona: 'oggi' },
    { id: 'calendario', nome: t('Calendario'), icona: 'calendario' },
    { id: 'inbox', nome: t('Inbox'), icona: 'inbox' },
    { id: 'note', nome: t('Note'), icona: 'nota' },
    { id: 'profilo', nome: t('Profilo'), icona: 'profilo' },
  ];
</script>

{#snippet voce(v: Voce)}
  <a href="#/{v.id}" aria-current={rotta.nome === v.id ? 'page' : undefined}>
    {#if v.id === 'profilo' && !admin}<span class="foto" class:attiva={rotta.nome === 'profilo'}><Avatar nome={app.utente?.display_name ?? ''} persona={app.utente?.id} size={26} tono="neutro" /></span>
    {:else}<Icona nome={v.icona} spessore={rotta.nome === v.id ? 1.6 : 1.5} />{/if}{v.nome}
    {#if v.id === 'inbox' && app.inbox.unread && rotta.nome !== 'inbox'}
      <span class="conta"><span class="nascosto">{t('Non lette:')} </span>{app.inbox.unread > 99 ? '99+' : app.inbox.unread}</span>
    {:else if v.id === 'persone' && app.meta?.pending && rotta.nome !== 'persone'}
      <span class="conta"><span class="nascosto">{t('Richieste in attesa:')} </span>{app.meta.pending}</span>
    {:else if v.id === 'profilo' && !admin && app.meta?.pending && rotta.nome !== 'profilo'}
      <span class="conta"><span class="nascosto">{t('Richieste in attesa:')} </span>{app.meta.pending}</span>
    {/if}
  </a>
{/snippet}

<nav aria-label={t('Navigazione principale')} class:gestione={admin}>
  {#if admin}
    {#each gestione as v (v.id)}{@render voce(v)}{/each}
  {:else}
    {@render voce(voci[0]!)}
    {@render voce(voci[1]!)}
    {@render voce(voci[3]!)}
    {#if notaNuova}
      <a href="#/{notaNuova}" class="aggiungi" aria-label={t('Nuova nota')}><Icona nome="piu" spessore={1.8} /></a>
    {:else if sceglie}
      <button type="button" class="aggiungi" aria-label={t('Crea')} aria-haspopup="dialog" onclick={() => (crea = true)}><Icona nome="piu" spessore={1.8} /></button>
    {:else}
      <a href="#/{nuovo}" class="aggiungi" aria-label={t('Nuovo evento')}><Icona nome="piu" spessore={1.8} /></a>
    {/if}
    {@render voce(voci[2]!)}
    {@render voce(voci[4]!)}
  {/if}
</nav>

{#if crea}<Crea percorso={nuovo} onclose={() => (crea = false)} />{/if}

<style>
  nav { position: fixed; z-index: 10; left: 0; right: 0; bottom: 0; padding: 6px 10px calc(6px + max(var(--basso), 6px)); background: var(--sfondo); border-top: 1px solid var(--filetto); display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); align-items: center; max-width: 620px; margin: 0 auto; }
  a { position: relative; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px; min-height: 48px; color: var(--attenuato); font-size: var(--t-xs); }
  nav.gestione { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  a[aria-current='page'] { color: var(--inchiostro); font-weight: 600; }
  .foto { display: flex; border-radius: 50%; outline: 2px solid transparent; outline-offset: 1px; }
  .foto.attiva { outline-color: var(--inchiostro); }
  .aggiungi { display: flex; align-items: center; justify-content: center; justify-self: center; width: 50px; height: 50px; border-radius: 50%; background: var(--inchiostro); color: var(--sfondo); }
  .conta { position: absolute; top: 2px; left: calc(50% + 6px); min-width: 16px; height: 16px; padding: 0 4px; border-radius: 8px; background: var(--accento); color: var(--su-accento); font-size: var(--t-xs); font-weight: 600; display: flex; align-items: center; justify-content: center; }
  @media (min-width: 900px) { nav { display: none; } }
</style>
