<!-- Le novità dell'ultima versione, una volta sola. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import { t } from '../i18n';
  import Foglio from './Foglio.svelte';
  import { cosaFare, NOVITA } from '../novita';
  import { appGiaUsata, novitaLetta, novitaLette } from '../store.svelte';

  const fare = untrack(() => cosaFare(novitaLetta(NOVITA.versione), appGiaUsata));
  let aperto = $state(fare === 'mostra');
  if (fare === 'segna') untrack(() => novitaLette(NOVITA.versione));

  function chiudi() {
    aperto = false;
    novitaLette(NOVITA.versione);
  }
</script>

{#if aperto}
  <Foglio titolo={t('Novità')} onclose={chiudi}>
    <ul>{#each NOVITA.righe() as riga (riga)}<li>{riga}</li>{/each}</ul>
    <button type="button" class="pulsante pieno" onclick={chiudi}>{t('Ho capito')}</button>
  </Foglio>
{/if}

<style>
  ul { display: flex; flex-direction: column; }
  li { padding: 12px 0; border-bottom: 1px solid var(--filetto); font-size: var(--t-b); line-height: 1.4; text-wrap: pretty; }
  li:first-child { padding-top: 0; }
</style>
