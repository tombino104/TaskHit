<!-- La bacheca: gli annunci sono foglietti appesi con una puntina. La «presa visione» li timbra. -->
<script lang="ts">
  import { t } from '../i18n';
  import { api, type Annuncio } from '../api';
  import { app, avvisa, messaggio, presaVisione, sincronizza } from '../store.svelte';
  import { orologio } from '../orologio.svelte';
  import { pezzi, storto } from '../annunci';
  import { dondolio } from '../dondolio';
  import { etichettaGruppo, gruppoDi } from '../events';
  import { quantoFa } from '../dates';
  import Icona from './Icona.svelte';

  const PRIMI = 5;
  const ALTRI = 10;
  const tutti = $derived(app.inbox.announcements ?? []);
  let quanti = $state(PRIMI);
  const daVedere = $derived(tutti.slice(quanti).filter((a) => !a.read).length);
  let daTogliere = $state('');
  let occupato = $state(false);
  /** Quelli timbrati adesso: il timbro cade solo su di loro. */
  let appena = $state<string[]>([]);

  async function vista(a: Annuncio) {
    appena.push(a.id);
    try { await presaVisione(a.id); } catch (e) { avvisa(messaggio(e)); }
  }
  async function togli(a: Annuncio) {
    if (daTogliere !== a.id) { daTogliere = a.id; return; }
    occupato = true;
    try { await api.eliminaAnnuncio(a.id); await sincronizza(); avvisa(t('Annuncio eliminato.')); }
    catch (e) { avvisa(messaggio(e)); }
    finally { occupato = false; daTogliere = ''; }
  }
</script>

<div class="bacheca" use:dondolio>
  {#each tutti.slice(0, quanti) as a, i (a.id)}
    {@const gruppo = gruppoDi(app.meta, a.group_id)}
    <article class:visto={a.read} style:--storto="{storto(a.id)}deg" style:--peso={i % 2 ? -.8 : 1}>
      <span class="puntina" aria-hidden="true"></span>
      <div class="dato testa">
        <span class="segni">
          {#if !a.read}<span class="nuovo">{t('Da vedere')}</span>{/if}
          {#if a.important}<span class="forte">{t('! Importante')}</span>{/if}
          {#if a.mentions.some((m) => m.id === app.utente?.id)}<span class="forte">{t('@ Ti menziona')}</span>{/if}
          <span>{etichettaGruppo(gruppo)}</span>
        </span>
        <span class="quando">{quantoFa(a.at, orologio.adesso)}</span>
      </div>
      <p>{#each pezzi(a.text, a.mentions) as p, n (n)}{#if p.chi}<mark class:io={p.chi === app.utente?.id}>{p.testo}</mark>{:else}{p.testo}{/if}{/each}</p>
      <div class="piede">
        <span class="autore">
          <span>{t('da {chi}', { chi: a.author })}</span>
          {#if a.can_delete}
            <button type="button" class="collegamento" disabled={occupato || !app.online} onclick={() => togli(a)}>{daTogliere === a.id ? t('Tocca ancora per eliminare') : t('Elimina')}</button>
          {/if}
        </span>
        {#if a.read}
          <span class="timbro" class:cade={appena.includes(a.id)}><Icona nome="spunta" size={14} spessore={2} />{t('Visto')}</span>
        {:else}
          <button type="button" class="pulsante accento prendi" disabled={!app.online} onclick={() => vista(a)}>{t('Presa visione')}</button>
        {/if}
      </div>
    </article>
  {:else}
    <p class="vuoto">{t('Nessun annuncio. Qui compaiono i messaggi dei rappresentanti.')}</p>
  {/each}
</div>

{#if tutti.length > quanti}
  <button type="button" class="pulsante tratteggiato" onclick={() => (quanti += ALTRI)}>
    {daVedere ? t('Mostra di più ({n} da vedere)', { n: daVedere }) : t('Mostra di più')}
  </button>
{/if}

<style>
  .bacheca { display: flex; flex-direction: column; gap: 24px; padding-top: 14px; }
  /* Da vedere: bordo pastello e un alone che chiamano l'occhio. Visto: grigio, ricavato dai colori del tema. */
  article {
    --carta: color-mix(in srgb, var(--nuovo) 9%, var(--superficie));
    position: relative; display: flex; flex-direction: column; gap: 8px; padding: 22px 16px 12px; background: var(--carta);
    border: 2px solid var(--nuovo); border-radius: 3px 3px 14px 3px / 3px 3px 6px 3px;
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--nuovo) 24%, transparent), 0 14px 18px -14px rgba(0, 0, 0, .45);
    transform-origin: 50% 0; rotate: calc(var(--storto) + var(--vento, 0deg) * var(--peso));
  }
  article.visto {
    --carta: color-mix(in srgb, var(--inchiostro) 4%, var(--sfondo));
    border: 1px solid var(--filetto); box-shadow: 0 1px 2px rgba(0, 0, 0, .06);
  }
  .puntina {
    position: absolute; top: -9px; left: calc(50% - 8px); width: 16px; height: 16px; border-radius: 50%;
    background: radial-gradient(circle at 35% 30%, color-mix(in srgb, var(--nuovo) 35%, #FFFFFF), var(--nuovo) 55%, color-mix(in srgb, var(--nuovo) 75%, #000000));
    box-shadow: 0 3px 4px rgba(0, 0, 0, .35);
  }
  .visto .puntina { background: radial-gradient(circle at 35% 30%, var(--superficie), var(--attenuato) 65%); box-shadow: 0 1px 2px rgba(0, 0, 0, .3); }
  .testa { display: flex; align-items: flex-start; justify-content: space-between; gap: 8px; letter-spacing: .07em; }
  .segni { display: flex; flex-wrap: wrap; gap: 4px 8px; }
  .nuovo { padding: 0 6px; background: var(--nuovo); color: var(--su-nuovo); font-weight: 600; }
  .forte { color: var(--accento); font-weight: 600; }
  .visto .forte, .visto mark:not(.io), .visto .collegamento { color: var(--attenuato); }
  .visto mark.io { background: var(--filetto); color: var(--inchiostro); }
  .quando { flex: none; color: var(--attenuato); }
  p { font-size: var(--t-b); line-height: 1.45; white-space: pre-wrap; overflow-wrap: anywhere; }
  article:not(.visto) p { font-weight: 500; }
  .visto p { color: var(--inchiostro-2); }
  mark { background: none; color: var(--accento); font-weight: 600; }
  mark.io { background: var(--accento); color: var(--su-accento); border-radius: 3px; padding: 0 3px; }
  .piede { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 44px; font-size: var(--t-s); color: var(--attenuato); }
  .autore { display: flex; flex-wrap: wrap; align-items: center; gap: 0 12px; min-width: 0; }
  .prendi { flex: none; min-height: 40px; font-size: var(--t-m); background: var(--nuovo); border-color: var(--nuovo); color: var(--su-nuovo); font-weight: 600; }
  .timbro {
    flex: none; display: inline-flex; align-items: center; gap: 4px; padding: 4px 9px; border: 2px solid var(--attenuato); border-radius: 5px;
    color: var(--attenuato); font-family: var(--font-dati); font-size: var(--t-s); font-weight: 600; letter-spacing: .14em; text-transform: uppercase; rotate: -8deg;
  }
  @media (prefers-reduced-motion: no-preference) { .timbro.cade { animation: timbra .3s cubic-bezier(.3, 1.5, .5, 1); } }
  @keyframes timbra { from { opacity: 0; scale: 2.2; } }
  .vuoto { padding: 4px 0; font-size: var(--t-m); color: var(--attenuato); text-wrap: pretty; }
</style>
