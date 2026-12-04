<script lang="ts">
  // Il permesso non si può chiedere da soli: un invito in «Oggi», che si può rimandare per sempre.
  import { t } from '../i18n';
  import { app, avvisa, messaggio } from '../store.svelte';
  import { attivaNotifiche, notifiche, rimandaInvito } from '../notifiche.svelte';

  let occupato = $state(false);
  const mostra = $derived(!!app.utente && app.utente.role !== 'admin' && app.online && notifiche.supporto === 'si'
    && notifiche.permesso === 'default' && !notifiche.attive && !notifiche.invitoRimandato);

  async function attiva() {
    occupato = true;
    try { await attivaNotifiche(app.utente!.id, app.eventi); avvisa(t('Notifiche attive.')); }
    catch (e) { avvisa(messaggio(e)); rimandaInvito(); }
    finally { occupato = false; }
  }
</script>

{#if mostra}
  <aside>
    <p><strong>{t('Vuoi le notifiche?')}</strong> {t('Ti avvisiamo di nuovi eventi, modifiche e promemoria.')}</p>
    <div>
      <button type="button" class="pulsante pieno" disabled={occupato} aria-busy={occupato} onclick={attiva}>{t('Attiva')}</button>
      <button type="button" class="collegamento" onclick={rimandaInvito}>{t('Non ora')}</button>
    </div>
  </aside>
{/if}

<style>
  aside { display: flex; flex-direction: column; gap: 8px; padding: 14px; border: 1px solid var(--inchiostro); background: var(--superficie); font-size: var(--t-m); line-height: 1.45; }
  div { display: flex; align-items: center; gap: 16px; }
</style>
