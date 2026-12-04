<script lang="ts">
  import { frecce } from '../frecce';
  import { t } from '../i18n';
  import Annunci from '../ui/Annunci.svelte';
  import Approvazioni from '../ui/Approvazioni.svelte';
  import { rotta } from '../router.svelte';
  import { app, avvisa, leggiTutto, messaggio, segnaNotifica, svuotaInbox } from '../store.svelte';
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
    if (n.kind === 'note') {
      const a = n.payload.action;
      if (a === 'review') return { testo: t('? Nota da approvare'), tono: 'accento' };
      if (a === 'published') return { testo: t('+ Nuova nota'), tono: 'accento' };
      if (a === 'updated') return { testo: t('→ Nota aggiornata'), tono: 'pieno' };
      if (a === 'approved') return { testo: t('✓ Nota approvata'), tono: 'pieno' };
      if (a === 'changes') return { testo: t('→ Modifiche richieste'), tono: 'accento' };
      if (a === 'link') return { testo: t('? Appunti da collegare'), tono: 'accento' };
      if (a === 'linked') return { testo: t('✓ Appunti collegati'), tono: 'pieno' };
      if (a === 'refused') return { testo: t('× Collegamento rifiutato'), tono: 'tenue' };
      return { testo: t('× Nota eliminata'), tono: 'tenue' };
    }
    if (n.payload.turns) return { testo: t('+ Turni aperti'), tono: 'accento' };
    if (n.kind === 'added') return { testo: t('+ Aggiunto'), tono: 'accento' };
    if (n.kind === 'modified') return { testo: t('→ Modificato'), tono: 'pieno' };
    if (n.kind === 'deleted') return { testo: t('× Eliminato'), tono: 'tenue' };
    if (n.kind === 'proposal') return { testo: t('? Da approvare'), tono: 'accento' };
    return n.payload.outcome === 'approved' ? { testo: t('✓ Proposta approvata'), tono: 'pieno' } : { testo: t('× Proposta rifiutata'), tono: 'tenue' };
  }
  const chi = (n: Notifica): string => {
    if (n.kind === 'note') return t('da {chi}', { chi: n.actor ?? t('qualcuno') });
    if (n.kind === 'proposal') return t('proposta di {chi}', { chi: n.actor ?? t('qualcuno') });
    if (n.kind === 'decision') return t('da {chi}', { chi: n.actor ?? t('qualcuno') });
    return n.payload.approver ? t('proposta da {chi} · approvata da {approvatore}', { chi: n.actor, approvatore: n.payload.approver }) : t('da {chi}', { chi: n.actor ?? t('qualcuno') });
  };
  /** Dove porta la notifica: l'approvazione, l'evento se esiste ancora, altrimenti niente. */
  const destinazione = (n: Notifica): string | undefined =>
    n.kind === 'note' ? (n.payload.action === 'deleted' ? undefined : n.payload.event ? `#/evento/${n.payload.event.id}` : `#/nota/${n.payload.note!.id}`) :
    n.kind === 'proposal' ? '#/inbox/approvazioni' : n.event_id && app.eventi.some((e) => e.id === n.event_id) ? `#/evento/${n.event_id}` : undefined;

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

  /** Le tre schede stanno nella stessa pagina: #/inbox, #/inbox/annunci (la bacheca) e #/inbox/approvazioni. */
  const scheda = $derived(rotta.arg === 'annunci' || rotta.arg === 'approvazioni' ? rotta.arg : 'notifiche');
  let svuotare = $state(false);
  $effect(() => { void scheda; svuotare = false; });
  async function svuota() {
    if (!svuotare) { svuotare = true; return; }
    try { await svuotaInbox(); } catch (e) { avvisa(messaggio(e)); } finally { svuotare = false; }
  }
  const annunciNuovi = $derived((app.inbox.announcements ?? []).filter((a) => !a.read).length);
  const novita = $derived(app.inbox.unread - annunciNuovi);

  async function segnaUna(n: Notifica) {
    try { await segnaNotifica(n.id, !n.read); } catch (e) { avvisa(messaggio(e)); }
  }

  /** Strisciata a destra o a sinistra: la notifica passa da letta a non letta e viceversa, come su WhatsApp. */
  function striscia(nodo: HTMLElement, fai: () => void) {
    let x0 = 0, y0 = 0, id = -1, orizzontale = false, mosso = false;
    const fine = () => { id = -1; nodo.style.transition = ''; nodo.style.transform = ''; nodo.parentElement?.style.setProperty('--tiro', '0'); };
    const giu = (e: PointerEvent) => { if (e.pointerType === 'mouse' || id !== -1) return; id = e.pointerId; x0 = e.clientX; y0 = e.clientY; orizzontale = false; mosso = false; };
    const muovi = (e: PointerEvent) => {
      if (e.pointerId !== id) return;
      const dx = e.clientX - x0, dy = e.clientY - y0;
      if (!orizzontale) {
        if (Math.abs(dy) > 10 && Math.abs(dy) > Math.abs(dx)) { id = -1; return; }
        if (Math.abs(dx) < 10) return;
        orizzontale = true; mosso = true;
        nodo.setPointerCapture(id);
      }
      const t = Math.max(-140, Math.min(140, dx));
      nodo.style.transition = 'none';
      nodo.style.transform = `translateX(${t}px)`;
      nodo.parentElement?.style.setProperty('--tiro', String(Math.min(1, Math.abs(t) / 80)));
      nodo.parentElement?.setAttribute('data-verso', t > 0 ? 'destra' : 'sinistra');
    };
    const su = (e: PointerEvent) => {
      if (e.pointerId !== id) return;
      const dx = e.clientX - x0;
      const scatta = orizzontale && Math.abs(dx) >= 80;
      fine();
      if (scatta) fai();
    };
    const clic = (e: MouseEvent) => { if (mosso) { e.preventDefault(); e.stopPropagation(); mosso = false; } };
    nodo.addEventListener('pointerdown', giu);
    nodo.addEventListener('pointermove', muovi);
    nodo.addEventListener('pointerup', su);
    nodo.addEventListener('pointercancel', fine);
    nodo.addEventListener('click', clic, true);
    return {
      update(nuova: () => void) { fai = nuova; },
      destroy() {
        nodo.removeEventListener('pointerdown', giu);
        nodo.removeEventListener('pointermove', muovi);
        nodo.removeEventListener('pointerup', su);
        nodo.removeEventListener('pointercancel', fine);
        nodo.removeEventListener('click', clic, true);
      },
    };
  }

  async function segna() {
    try { await leggiTutto(); } catch (e) { avvisa(messaggio(e)); }
  }
</script>

<div class="schermata con-menu inbox">
  <header>
    <h1>{t('Inbox')}</h1>
    <div class="comandi">
      {#if app.inbox.unread}<button type="button" class="collegamento" disabled={!app.online} onclick={segna}>{t('Segna tutto come letto')}</button>{/if}
      {#if scheda === 'notifiche' && app.inbox.items.length}<button type="button" class="collegamento" disabled={!app.online} onclick={svuota}>{svuotare ? t('Tocca ancora per svuotare') : t('Svuota notifiche')}</button>{/if}
    </div>
  </header>

  <nav aria-label={t('Sezioni inbox')} class="schede">
    <a href="#/inbox" aria-current={scheda === 'notifiche' ? 'page' : undefined}>{t('Notifiche')} {#if novita > 0}<span class="pallino">{novita}</span>{/if}</a>
    <a href="#/inbox/annunci" aria-current={scheda === 'annunci' ? 'page' : undefined}>{t('Bacheca')} {#if annunciNuovi}<span class="pallino">{annunciNuovi}</span>{/if}</a>
    {#if proposte}
      <a href="#/inbox/approvazioni" aria-current={scheda === 'approvazioni' ? 'page' : undefined}>{decide ? t('Da approvare') : t('Le mie proposte')} {#if app.inbox.to_approve}<span class="pallino">{app.inbox.to_approve}</span>{/if}</a>
    {/if}
  </nav>

  {#if scheda === 'annunci'}
    <Annunci />
  {:else if scheda === 'approvazioni'}
    <Approvazioni />
  {:else}
  <div role="radiogroup" {@attach frecce} aria-label={t('Filtra per tipo di modifica')} class="filtri">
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
          <div class="scorri" class:letta={n.read}>
          <span class="sotto" aria-hidden="true">{n.read ? t('Non letta') : t('Letta')}</span>
          <a href={destinazione(n)} class="voce-inbox" class:eliminato={n.kind === 'deleted'} use:striscia={() => segnaUna(n)}>
            <span class="dato testa">
              <span class={a.tono}>{a.testo}</span>
              <span class="tenue">{ora(n.at)}{#if !n.read}<i><span class="nascosto">{t('Non letta')}</span></i>{/if}</span>
            </span>
            {#if n.kind === 'note'}
              <span class="nome">{n.payload.note!.title}</span>
              {#if n.payload.event}<span class="riga">{t('Per l’evento «{titolo}»', { titolo: n.payload.event.title })}</span>{/if}
              {#if n.payload.comment}<span class="riga">{n.payload.comment}</span>{/if}
            {:else}
            <span class="nome">{n.payload.event.title}</span>
            <span class="riga"><i class="quadratino" style:background={colore(app.meta, n.payload.event.tag_id)}></i>{metaNotifica(app.meta, n.payload.event)}</span>
            {#if nomeSoggetto(app.meta, n.payload.event)}
              <span class="riga">{t('Per {nome}', { nome: nomeSoggetto(app.meta, n.payload.event) })}</span>
            {/if}
            {#if (n.payload.turns ?? 0) > 1}
              <span class="riga">{t('{n} date tra cui scegliere', { n: n.payload.turns! })}</span>
            {/if}
            {#if riga}
              <span class="differenza">
                <span class="dato tenue">{riga.campo}</span>
                <span><s>{riga.prima}</s> → <strong>{riga.dopo}</strong></span>
              </span>
            {/if}
            {/if}
            <span class="chi">{chi(n)}</span>
          </a>
          <button type="button" class="collegamento segna-una" disabled={!app.online} onclick={() => segnaUna(n)}>{n.read ? t('Segna come non letta') : t('Segna come letta')}</button>
          </div>
        {/each}
      </section>
    {:else}
      <p class="vuoto">{filtro === 'tutto' ? t('Nessuna notifica. Le modifiche agli eventi pubblici compaiono qui.') : t('Nessuna notifica di questo tipo. Le modifiche agli eventi pubblici compaiono qui.')}</p>
    {/each}
  </div>
  {/if}
</div>

<style>
  .inbox { gap: 12px; }
  header { display: flex; align-items: flex-end; justify-content: space-between; gap: 12px; }
  .comandi { display: flex; flex-direction: column; align-items: flex-end; text-align: right; }
  .comandi .collegamento { min-height: 32px; font-size: var(--t-s); }
  h1 { font-size: var(--t-6xl); line-height: .9; }
  .filtri { display: flex; flex-wrap: wrap; gap: 8px 6px; }
  .filtri .scelta { flex: none; min-height: 36px; padding: 0 10px; font-size: var(--t-s); }
  section { display: flex; flex-direction: column; }
  h2 { margin-top: 8px; }
  .scorri { position: relative; overflow: hidden; border-bottom: 1px solid var(--filetto); }
  .sotto { position: absolute; inset: 0; display: flex; align-items: center; padding: 0 18px; background: var(--accento); color: var(--su-accento); font-size: var(--t-s); font-weight: 600; opacity: var(--tiro, 0); }
  .scorri:global([data-verso='destra']) .sotto { justify-content: flex-start; }
  .scorri:global([data-verso='sinistra']) .sotto { justify-content: flex-end; }
  .scorri .voce-inbox { position: relative; background: var(--sfondo); touch-action: pan-y; transition: transform .2s ease; }
  .segna-una { position: relative; background: var(--sfondo); width: 100%; text-align: left; padding: 0 0 12px; font-size: var(--t-s); }
  .voce-inbox { display: flex; flex-direction: column; gap: 4px; padding: 12px 0 8px; }
  .testa { display: flex; align-items: center; justify-content: space-between; letter-spacing: .07em; }
  .testa .accento { color: var(--accento); }
  .testa .pieno { color: var(--inchiostro); }
  .testa .tenue { display: flex; align-items: center; gap: 8px; }
  .testa i { width: 8px; height: 8px; border-radius: 50%; background: var(--accento); }
  .nome { font-family: var(--font-titoli); font-size: var(--t-2xl); line-height: 1.08; overflow-wrap: anywhere; }
  .eliminato .nome { text-decoration: line-through; color: var(--attenuato); }
  .riga { display: flex; align-items: center; gap: 6px; font-size: var(--t-s); color: var(--inchiostro-2); }
  .differenza { margin-top: 4px; display: grid; grid-template-columns: 62px minmax(0, 1fr); align-items: baseline; gap: 8px; padding: 8px 10px; background: var(--superficie); border: 1px solid var(--filetto); font-family: var(--font-dati); font-size: var(--t-s); overflow-wrap: anywhere; }
  s { color: var(--attenuato); }
  strong { font-weight: 500; }
  .chi { font-size: var(--t-s); color: var(--attenuato); }
  .vuoto { padding: 18px 0; font-size: var(--t-m); color: var(--attenuato); text-wrap: pretty; }
</style>
