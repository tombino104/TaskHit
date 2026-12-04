<script lang="ts">
  import { t } from '../i18n';
  // Avviso in cima alla pagina quando il server non si raggiunge.
  import { app } from '../store.svelte';
  import { momento } from '../dates';

  let { onriprova }: { onriprova: () => Promise<void> } = $props();
  let occupato = $state(false);

  async function riprova() {
    occupato = true;
    try { await onriprova(); } finally { occupato = false; }
  }
</script>

{#if !app.online}
  <div class="banda" role="status">
    <div class="voce">
      <strong>{app.rete ? t('Server non raggiungibile') : t('Sei offline')}</strong>
      <span>{app.rete ? t('Il server di TaskHit al momento non risponde.') : t('Manca la connessione a internet.')}
        {!app.utente ? t('Per accedere serve il collegamento: riprova tra poco.')
          : app.utente.role === 'admin' ? t('Vedi i dati salvati su questo dispositivo, ma non puoi modificare nulla.')
          : t('Puoi creare eventi e scrivere note private: partiranno quando torna il collegamento. Gli eventi già inviati e le note della classe si possono solo vedere.')}</span>
      {#if app.utente && app.ultimaSync}<span class="quando">{t('Dati aggiornati: {quando}', { quando: momento(app.ultimaSync / 1000) })}</span>{/if}
    </div>
    <button type="button" disabled={occupato} aria-busy={occupato} onclick={riprova}>{t('Riprova')}</button>
  </div>
{/if}

<style>
  .banda { position: sticky; top: 0; z-index: 8; display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: max(12px, calc(env(safe-area-inset-top) + 8px)) var(--margine) 12px; background: #FFD6C2; color: #3B1507; border-bottom: 2px solid #C2410C; }
  .voce { gap: 2px; font-size: var(--t-s); }
  strong { font-size: var(--t-b); font-weight: 600; }
  .quando { font-family: var(--font-dati); font-size: var(--t-xs); }
  button { flex: none; min-height: 40px; padding: 0 12px; border: 1px solid currentColor; font-size: var(--t-m); }
  /* La tacca del telefono è già coperta dalla banda. */
  .banda + :global(.schermata) { --alto: 18px; }
  :global(:root[data-tipo='scuro']) .banda { background: #4C2414; color: #FFE4D6; border-bottom-color: #F97316; }
</style>
