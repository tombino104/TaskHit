<script lang="ts">
  import { frecce } from '../frecce';
  import { t } from '../i18n';
  import Foglio from '../ui/Foglio.svelte';
  import Spunte from '../ui/Spunte.svelte';
  import { app, scegliFiltri } from '../store.svelte';
  import { filtriAttivi, SENZA_FILTRI, type Filtri, type Visibilita } from '../events';

  let { onclose, conta }: { onclose: () => void; conta: (f: Filtri) => number } = $props();
  const n = $derived(conta(app.filtri));
  const VISIBILITA: [Visibilita, string][] = [['tutti', t('Tutti')], ['pubblici', t('Pubblici')], ['privati', t('Privati')]];
</script>

<Foglio titolo={t('Filtra')} {onclose}>
  {#snippet azione()}
    <div class="azioni">
      {#if filtriAttivi(app.filtri, app.meta)}<button type="button" class="collegamento" onclick={() => scegliFiltri(SENZA_FILTRI)}>{t('Mostra tutto')}</button>{/if}
      <button type="button" class="collegamento" onclick={onclose}>{t('Chiudi')}</button>
    </div>
  {/snippet}

  <p class="nota">{t('Togli la spunta a ciò che non vuoi vedere. La scelta resta salvata nel tuo account.')}</p>

  <fieldset>
    <legend class="dato">{t('Tipo di evento')}</legend>
    <div class="spunte"><Spunte quali="tipi" /></div>
  </fieldset>

  <fieldset>
    <legend class="dato">{t('Materie')}</legend>
    <div class="spunte"><Spunte quali="materie" /></div>
  </fieldset>

  <fieldset>
    <legend class="dato">{t('Visibilità')}</legend>
    <div role="radiogroup" {@attach frecce} aria-label={t('Visibilità')} class="segmenti">
      {#each VISIBILITA as [id, nome] (id)}
        <button type="button" role="radio" aria-checked={app.filtri.visibilita === id} onclick={() => scegliFiltri({ ...app.filtri, visibilita: id })}>{nome}</button>
      {/each}
    </div>
  </fieldset>

  <button type="button" class="pulsante pieno grande" onclick={onclose}>{n === 1 ? t('Mostra 1 evento') : t('Mostra {n} eventi', { n })}</button>
</Foglio>

<style>
  .azioni { display: flex; gap: 16px; }
  legend { padding: 0 0 8px; }
  .spunte { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); column-gap: 16px; }
</style>
