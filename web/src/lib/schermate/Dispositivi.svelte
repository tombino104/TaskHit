<!-- I dispositivi collegati al proprio account, e come disconnetterli. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { t } from '../i18n';
  import Icona from '../ui/Icona.svelte';
  import Foglio from '../ui/Foglio.svelte';
  import { api, type Dispositivo } from '../api';
  import { app, avvisa, disconnetti, messaggio } from '../store.svelte';
  import { orologio } from '../orologio.svelte';
  import { descrizioneDi, nomeDispositivo } from '../dispositivi';
  import { quantoFa } from '../dates';

  let elenco = $state<Dispositivo[] | null>(null);
  let errore = $state('');
  /** Il dispositivo da disconnettere; `tutti` = tutti gli altri. */
  let scelto = $state<Dispositivo | 'tutti' | null>(null);
  let password = $state('');
  let rifiuto = $state('');
  let occupato = $state(false);

  async function carica() {
    errore = '';
    try { elenco = (await api.dispositivi()).devices; } catch (e) { errore = messaggio(e); }
  }
  onMount(() => void carica());

  const altri = $derived(elenco?.filter((d) => !d.current).length ?? 0);
  function chiedi(d: Dispositivo | 'tutti') { scelto = d; password = rifiuto = ''; }

  async function conferma(ev: SubmitEvent) {
    ev.preventDefault();
    const quale = scelto;
    if (!quale) return;
    rifiuto = ''; occupato = true;
    try {
      await disconnetti(password, quale === 'tutti' ? undefined : quale.id);
      password = ''; scelto = null;
      avvisa(quale === 'tutti' ? t('Gli altri dispositivi sono stati disconnessi.') : t('Dispositivo disconnesso.'));
      await carica();
    } catch (e) { rifiuto = messaggio(e); } finally { occupato = false; }
  }
</script>

<div class="schermata con-menu dispositivi">
  <a href="#/profilo" class="torna"><Icona nome="sinistra" size={20} />{t('Profilo')}</a>
  <h1 class="titolo sottolineato">{t('Dispositivi collegati')}</h1>

  {#if errore}
    <p class="errore" role="alert">{errore}</p>
    <button type="button" class="pulsante" onclick={carica}>{t('Riprova')}</button>
  {:else if !elenco}
    <p class="dato" role="status">{t('Caricamento…')}</p>
  {:else}
    <ul>
      {#each elenco as d (d.id)}
        {@const x = descrizioneDi(d)}
        <li>
          <Icona nome={x.kind} size={30} />
          <div class="cosa">
            <span class="nome serif">{nomeDispositivo(x)}</span>
            <span>{[x.browser, x.installed ? t('app installata') : ''].filter(Boolean).join(' · ')}</span>
            <span class="tenue">
              {#if d.current}<strong>{t('Questo dispositivo')}</strong>{:else}{t('Usato {quando}', { quando: quantoFa(d.last_seen, orologio.adesso) })}{/if}
              {#if d.notifications} · {t('notifiche attive')}{/if}
            </span>
          </div>
          {#if !d.current}
            <button type="button" class="collegamento" disabled={!app.online} onclick={() => chiedi(d)}>{t('Disconnetti')}</button>
          {/if}
        </li>
      {/each}
    </ul>
    <button type="button" class="pulsante grande" disabled={!altri || !app.online} onclick={() => chiedi('tutti')}>{t('Disconnetti tutti gli altri')}</button>
    <p class="nota">{t('Un dispositivo disconnesso deve rientrare con la password. Se non riconosci un accesso, cambia anche la password.')}</p>
  {/if}
</div>

{#if scelto}
  <Foglio titolo={t('Disconnetti')} onclose={() => (scelto = null)}>
    <p class="lede">{scelto === 'tutti' ? t('Tutti gli altri dispositivi usciranno dal tuo account.') : t('{dispositivo} uscirà dal tuo account.', { dispositivo: nomeDispositivo(descrizioneDi(scelto)) })}</p>
    <form onsubmit={conferma}>
      <label class="campo"><span class="dato">{t('Password')}</span><input type="password" bind:value={password} required autocomplete="current-password" /></label>
      {#if rifiuto}<p class="errore" role="alert">{rifiuto}</p>{/if}
      <button class="pulsante pieno grande" disabled={occupato || !app.online} aria-busy={occupato}>{occupato ? t('Derivo le chiavi…') : t('Disconnetti')}</button>
    </form>
  </Foglio>
{/if}

<style>
  .dispositivi { gap: 16px; }
  .titolo { margin-top: -8px; font-size: var(--t-5xl); line-height: .95; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; align-items: center; gap: 12px; padding: 14px 0; border-bottom: 1px solid var(--filetto); }
  li :global(svg) { flex: none; }
  .cosa { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; font-size: var(--t-s); color: var(--inchiostro-2); }
  .nome { font-size: var(--t-2xl); line-height: 1.1; color: var(--inchiostro); overflow-wrap: anywhere; }
  .tenue { color: var(--attenuato); }
  strong { font-weight: 600; color: var(--accento); }
  form { display: flex; flex-direction: column; gap: 16px; }
</style>
