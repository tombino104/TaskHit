<script lang="ts">
  import { t } from '../i18n';
  import Annunci from '../ui/Annunci.svelte';
  import { rotta } from '../router.svelte';
  import { app, avvisa, leggiTutto, messaggio } from '../store.svelte';
  import { orologio } from '../orologio.svelte';
  import { colore, nomeSoggetto, metaNotifica, righeModifiche } from '../events';
  import { decideProposte, vedeProposte } from '../lavori';
  import { giornoRelativo, ora } from '../dates';
  import type { Notifica } from '../api';

  type Filtro = 'tutto' | 'added' | 'modified' | 'deleted';
  let filtro = $state<Filtro>('tutto');
  const FILTRI: [Filtro, string][] = [['tutto', t('Tutto')], ['added', t('Aggiunte')], ['modified', t('Modifiche')], ['deleted', t('Eliminazioni')]];
  const proposte = $derived(!!app.utente && vedeProposte(app.utente, app.meta));
  const decide = $derived(!!app.utente && decideProposte(app.utente, app.meta));

  function azione(n: Notifica): { testo: string; tono: 'accento' | 'pieno' | 'tenue' } {
    if (n.kind === 'added') return { testo: t('+ Aggiunto'), tono: 'accento' };
    if (n.kind === 'modified') return { testo: t('→ Modificato'), tono: 'pieno' };
    if (n.kind === 'deleted') return { testo: t('× Eliminato'), tono: 'tenue' };
    if (n.kind === 'proposal') return { testo: t('? Da approvare'), tono: 'accento' };
    return n.payload.outcome === 'approved' ? { testo: t('✓ Proposta approvata'), tono: 'pieno' } : { testo: t('× Proposta rifiutata'), tono: 'tenue' };
  }
  const chi = (n: Notifica): string => {
    if (n.kind === 'proposal') return t('proposta di {chi}', { chi: n.actor ?? t('qualcuno') });
    if (n.kind === 'decision') return t('da {chi}', { chi: n.actor ?? t('qualcuno') });
    return n.payload.approver ? t('proposta da {chi} · approvata da {approvatore}', { chi: n.actor, approvatore: n.payload.approver }) : t('da {chi}', { chi: n.actor ?? t('qualcuno') });
  };
  /** Dove porta la notifica: l'approvazione, l'evento se esiste ancora, altrimenti niente. */
  const destinazione = (n: Notifica): string | undefined =>
    n.kind === 'proposal' ? '#/approvazioni' : n.event_id && app.eventi.some((e) => e.id === n.event_id) ? `#/evento/${n.event_id}` : undefined;

  const gruppi = $derived.by(() => {
    const out: { nome: string; voci: Notifica[] }[] = [];
    for (const n of app.inbox.items) {
      if (filtro !== 'tutto' && n.kind !== filtro) continue;
      const nome = giornoRelativo(n.at, orologio.adesso);
      const g = out.at(-1);
      if (g?.nome === nome) g.voci.push(n); else out.push({ nome, voci: [n] });
    }
    return out;
  });

  /** #/inbox/annunci apre la bacheca. */
  const annunci = $derived(rotta.arg === 'annunci');
  const annunciNuovi = $derived((app.inbox.announcements ?? []).filter((a) => !a.read).length);
  const novita = $derived(app.inbox.unread - annunciNuovi);

  async function segna() {
    try { await leggiTutto(); } catch (e) { avvisa(messaggio(e)); }
  }
</script>

<div class="schermata con-menu inbox">
  <header>
    <h1>{t('Inbox')}</h1>
    {#if app.inbox.unread}<button type="button" class="collegamento" disabled={!app.online} onclick={segna}>{t('Segna tutto come letto')}</button>{/if}
  </header>

  <nav aria-label={t('Sezioni inbox')} class="schede">
    <a href="#/inbox" aria-current={annunci ? undefined : 'page'}>{t('Notifiche')} {#if novita > 0}<span class="pallino">{novita}</span>{/if}</a>
    <a href="#/inbox/annunci" aria-current={annunci ? 'page' : undefined}>{t('Annunci')} {#if annunciNuovi}<span class="pallino">{annunciNuovi}</span>{/if}</a>
    {#if proposte}
      <a href="#/approvazioni">{decide ? t('Da approvare') : t('Le mie proposte')} {#if app.inbox.to_approve}<span class="pallino">{app.inbox.to_approve}</span>{/if}</a>
    {/if}
  </nav>

  {#if annunci}
    <Annunci />
  {:else}
  <div role="radiogroup" aria-label={t('Filtra per tipo di modifica')} class="filtri">
    {#each FILTRI as [id, nome] (id)}
      <button type="button" role="radio" class="scelta" aria-checked={filtro === id} onclick={() => (filtro = id)}>{nome}</button>
    {/each}
  </div>

  <div>
    {#each gruppi as g (g.nome)}
      <section>
        <h2 class="dato occhiello"><span>{g.nome}</span></h2>
        {#each g.voci as n (n.id)}
          {@const a = azione(n)}
          {@const riga = n.payload.changes ? righeModifiche(app.meta, n.payload.changes)[0] : undefined}
          <a href={destinazione(n)} class="voce-inbox" class:eliminato={n.kind === 'deleted'}>
            <span class="dato testa">
              <span class={a.tono}>{a.testo}</span>
              <span class="tenue">{ora(n.at)}{#if !n.read}<i><span class="nascosto">{t('Non letta')}</span></i>{/if}</span>
            </span>
            <span class="nome">{n.payload.event.title}</span>
            <span class="riga"><i class="quadratino" style:background={colore(app.meta, n.payload.event.tag_id)}></i>{metaNotifica(app.meta, n.payload.event)}</span>
            {#if nomeSoggetto(app.meta, n.payload.event)}
              <span class="riga">{t('Per {nome}', { nome: nomeSoggetto(app.meta, n.payload.event) })}</span>
            {/if}
            {#if riga}
              <span class="differenza">
                <span class="dato tenue">{riga.campo}</span>
                <span><s>{riga.prima}</s> → <strong>{riga.dopo}</strong></span>
              </span>
            {/if}
            <span class="chi">{chi(n)}</span>
          </a>
        {/each}
      </section>
    {:else}
      <p class="vuoto">{filtro === 'tutto' ? t('Nessuna notifica. Le modifiche agli eventi pubblici compaiono qui.') : t('Nessuna notifica di questo tipo. Le modifiche agli eventi pubblici compaiono qui.')}</p>
    {/each}
  </div>
  {/if}
</div>

<style>
  .inbox { gap: 14px; }
  header { display: flex; align-items: flex-end; justify-content: space-between; gap: 12px; }
  h1 { font-size: 64px; line-height: .9; }
  .filtri { display: flex; gap: 6px; overflow-x: auto; scrollbar-width: none; margin: 0 -2px; padding: 2px; }
  .filtri .scelta { flex: none; min-height: 34px; font-size: 13px; }
  section { display: flex; flex-direction: column; }
  h2 { margin-top: 8px; }
  .voce-inbox { display: flex; flex-direction: column; gap: 4px; padding: 12px 0 14px; border-bottom: 1px solid var(--filetto); }
  .testa { display: flex; align-items: center; justify-content: space-between; letter-spacing: .07em; }
  .testa .accento { color: var(--accento); }
  .testa .pieno { color: var(--inchiostro); }
  .testa .tenue { display: flex; align-items: center; gap: 8px; }
  .testa i { width: 8px; height: 8px; border-radius: 50%; background: var(--accento); }
  .nome { font-family: var(--font-titoli); font-size: 25px; line-height: 1.08; overflow-wrap: anywhere; }
  .eliminato .nome { text-decoration: line-through; color: var(--attenuato); }
  .riga { display: flex; align-items: center; gap: 6px; font-size: 12.5px; color: var(--inchiostro-2); }
  .differenza { margin-top: 4px; display: grid; grid-template-columns: 62px minmax(0, 1fr); align-items: baseline; gap: 8px; padding: 8px 10px; background: var(--superficie); border: 1px solid var(--filetto); font-family: var(--font-dati); font-size: 12px; overflow-wrap: anywhere; }
  s { color: var(--attenuato); }
  strong { font-weight: 500; }
  .chi { font-size: 12.5px; color: var(--attenuato); }
  .vuoto { padding: 18px 0; font-size: 14px; color: var(--attenuato); text-wrap: pretty; }
</style>
