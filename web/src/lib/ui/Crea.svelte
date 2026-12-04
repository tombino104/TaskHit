<!-- Il «+» di chi può creare più di una cosa: chiede cosa, poi apre quella. -->
<script lang="ts">
  import { t } from '../i18n';
  import Foglio from './Foglio.svelte';
  import Icona from './Icona.svelte';
  import NuovoAnnuncio from './NuovoAnnuncio.svelte';
  import { app } from '../store.svelte';
  import { vai } from '../router.svelte';
  import { gruppiPerAnnunci } from '../annunci';
  import { gruppiPerTurni } from '../plugins';

  let { percorso, onclose }: { percorso: string; onclose: () => void } = $props();

  const gruppi = $derived(gruppiPerAnnunci(app.utente, app.meta));
  let annuncio = $state(false);

  const turni = $derived(gruppiPerTurni(app.utente, app.meta).length > 0);

  function evento() { onclose(); vai(percorso); }
  function aTurno() { onclose(); vai(percorso.replace(/^nuovo/, 'turni')); }
</script>

{#if annuncio}
  <NuovoAnnuncio {gruppi} {onclose} />
{:else}
  <Foglio titolo={t('Cosa vuoi creare?')} {onclose}>
    <div class="voci">
      <button type="button" onclick={evento}>
        <Icona nome="calendario" />
        <span><strong>{t('Evento')}</strong><span>{t('Verifica, impegno, vacanza…')}</span></span>
      </button>
      {#if turni}
        <button type="button" disabled={!app.online} onclick={aTurno}>
          <Icona nome="persone" />
          <span><strong>{t('Interrogazione a turno')}</strong><span>{app.online ? t('La classe si prenota') : t('Serve la connessione')}</span></span>
        </button>
      {/if}
      <button type="button" disabled={!app.online} onclick={() => (annuncio = true)}>
        <Icona nome="campana" />
        <span><strong>{t('Annuncio')}</strong><span>{app.online ? t('Un messaggio alla classe') : t('Serve la connessione')}</span></span>
      </button>
    </div>
  </Foglio>
{/if}

<style>
  .voci { display: flex; flex-direction: column; margin-top: -12px; }
  button { display: flex; align-items: center; gap: 16px; min-height: 68px; text-align: left; border-bottom: 1px solid var(--filetto); }
  button > span { display: flex; flex-direction: column; gap: 2px; }
  strong { font-family: var(--font-titoli); font-weight: 400; font-size: var(--t-2xl); line-height: 1.1; }
  span span { font-size: var(--t-s); color: var(--inchiostro-2); }
  button:disabled { color: var(--attenuato); }
</style>
