<!-- La bacheca degli annunci nell'Inbox: quelli in evidenza e, a richiesta, la cronologia. -->
<script lang="ts">
  import { t } from '../i18n';
  import NuovoAnnuncio from './NuovoAnnuncio.svelte';
  import { api, type Annuncio } from '../api';
  import { app, avvisa, messaggio, sincronizza } from '../store.svelte';
  import { orologio } from '../orologio.svelte';
  import { dividiAnnunci, pezzi } from '../annunci';
  import { etichettaGruppo, gruppoDi } from '../events';
  import { quantoFa } from '../dates';

  /** Chi può scrivere, e dove: il rappresentante, nei gruppi stabili di cui fa parte. */
  const gruppi = $derived(app.utente?.role === 'rappresentante' ? (app.meta?.groups.filter((g) => g.mine && !g.work) ?? []) : []);
  const diviso = $derived(dividiAnnunci(app.inbox.announcements ?? [], orologio.adesso));
  let cronologia = $state(false);
  let scrivi = $state(false);
  let daTogliere = $state('');
  let occupato = $state(false);

  async function togli(a: Annuncio) {
    if (daTogliere !== a.id) { daTogliere = a.id; return; }
    occupato = true;
    try { await api.eliminaAnnuncio(a.id); await sincronizza(); avvisa(t('Annuncio eliminato.')); }
    catch (e) { avvisa(messaggio(e)); }
    finally { occupato = false; daTogliere = ''; }
  }
</script>

{#snippet voce(a: Annuncio)}
  {@const gruppo = gruppoDi(app.meta, a.group_id)}
  <article class:importante={a.important} class:nuovo={!a.read}>
    <div class="dato testa">
      <span class="segni">
        {#if a.important}<span class="forte">{t('! Importante')}</span>{/if}
        {#if a.mentions.some((m) => m.id === app.utente?.id)}<span class="forte">{t('@ Ti menziona')}</span>{/if}
        <span>{etichettaGruppo(gruppo)}</span>
      </span>
      <span class="quando">{quantoFa(a.at, orologio.adesso)}{#if !a.read}<i><span class="nascosto">{t('Non letta')}</span></i>{/if}</span>
    </div>
    <p>{#each pezzi(a.text, a.mentions) as p, i (i)}{#if p.chi}<mark class:io={p.chi === app.utente?.id}>{p.testo}</mark>{:else}{p.testo}{/if}{/each}</p>
    <div class="piede">
      <span>{t('da {chi}', { chi: a.author })}</span>
      {#if a.can_delete}
        <button type="button" class="collegamento" disabled={occupato || !app.online} onclick={() => togli(a)}>{daTogliere === a.id ? t('Tocca ancora per eliminare') : t('Elimina')}</button>
      {/if}
    </div>
  </article>
{/snippet}

{#if gruppi.length}
  <button type="button" class="pulsante pieno" disabled={!app.online} onclick={() => (scrivi = true)}>{t('Nuovo annuncio')}</button>
{/if}

<div>
  {#each diviso.recenti as a (a.id)}
    {@render voce(a)}
  {:else}
    <p class="vuoto">{diviso.passati.length ? t('Nessun annuncio recente.') : t('Nessun annuncio. Qui compaiono i messaggi dei rappresentanti.')}</p>
  {/each}
  {#if diviso.passati.length}
    <button type="button" class="collegamento storico" aria-expanded={cronologia} onclick={() => (cronologia = !cronologia)}>
      {cronologia ? t('Nascondi gli annunci passati') : t('Mostra gli annunci passati ({n})', { n: diviso.passati.length })}
    </button>
    {#if cronologia}{#each diviso.passati as a (a.id)}{@render voce(a)}{/each}{/if}
  {/if}
</div>

{#if scrivi}<NuovoAnnuncio {gruppi} onclose={() => (scrivi = false)} />{/if}

<style>
  article { display: flex; flex-direction: column; gap: 8px; padding: 14px 0; border-bottom: 1px solid var(--filetto); }
  article.importante { margin: 8px 0 0; padding: 12px 14px; border: 1px solid var(--accento); border-left-width: 4px; background: var(--superficie); }
  .testa { display: flex; align-items: flex-start; justify-content: space-between; gap: 10px; letter-spacing: .07em; }
  .segni { display: flex; flex-wrap: wrap; gap: 4px 10px; }
  .forte { color: var(--accento); }
  .quando { flex: none; display: flex; align-items: center; gap: 8px; color: var(--attenuato); }
  .testa i { width: 8px; height: 8px; border-radius: 50%; background: var(--accento); }
  p { font-size: 15.5px; line-height: 1.45; white-space: pre-wrap; overflow-wrap: anywhere; }
  .nuovo p { font-weight: 500; }
  mark { background: none; color: var(--accento); font-weight: 600; }
  mark.io { background: var(--accento); color: var(--su-accento); border-radius: 3px; padding: 0 3px; }
  .piede { display: flex; align-items: center; justify-content: space-between; gap: 10px; font-size: 12.5px; color: var(--attenuato); }
  .storico { min-height: 44px; margin-top: 6px; font-size: 13.5px; }
  .vuoto { padding: 18px 0; font-size: 14px; color: var(--attenuato); text-wrap: pretty; }
</style>
