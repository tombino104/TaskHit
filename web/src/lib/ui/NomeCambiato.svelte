<!-- Qualcun altro ha corretto il nome: è anche ciò con cui si entra, quindi va detto chiaramente. -->
<script lang="ts">
  import { t } from '../i18n';
  import Foglio from './Foglio.svelte';
  import { app, avvisoNomeLetto } from '../store.svelte';

  const utente = $derived(app.utente);
</script>

{#if utente?.renamed_from}
  <Foglio titolo={t('Il tuo nome è cambiato')} onclose={avvisoNomeLetto}>
    <p>{t('Prima eri {prima}, ora sei {dopo}.', { prima: utente.renamed_from, dopo: utente.display_name })}</p>
    <p>{t('La prossima volta che entri usa il nome nuovo. La password è la stessa di prima.')}</p>
    <dl>
      <dt>{t('Nome')}</dt><dd>{utente.first_name}</dd>
      <dt>{t('Cognome')}</dt><dd>{utente.last_name}</dd>
    </dl>
    <button type="button" class="pulsante pieno" onclick={avvisoNomeLetto}>{t('Ho capito')}</button>
  </Foglio>
{/if}

<style>
  p { font-size: 14.5px; line-height: 1.4; text-wrap: pretty; overflow-wrap: anywhere; }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 8px 16px; font-size: 14.5px; }
  dt { opacity: .7; }
  dd { margin: 0; font-weight: 600; overflow-wrap: anywhere; }
</style>
