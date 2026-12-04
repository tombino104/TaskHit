<!-- In Oggi: i giri di turni ancora aperti, per ritrovarli senza cercarli nel calendario. -->
<script lang="ts">
  import { t } from '../i18n';
  import Icona from './Icona.svelte';
  import { app } from '../store.svelte';
  import { orologio } from '../orologio.svelte';
  import { colore } from '../events';
  import { turniAperti } from '../turni';
  import { daSecondi, giornoBreve, maiuscola, meseBreve } from '../dates';

  const giri = $derived(turniAperti(app.eventi, orologio.adesso));
  const data = (secondi: number) => `${maiuscola(giornoBreve(daSecondi(secondi)))} ${daSecondi(secondi).getDate()} ${meseBreve(daSecondi(secondi))}`;
</script>

{#if giri.length}
  <section aria-label={t('Turni aperti')}>
    <h2 class="dato occhiello"><span>{t('Turni aperti')}</span><span>{giri.length}</span></h2>
    {#each giri as g (g.id)}
      <a href="#/evento/{g.evento.id}">
        <i class="quadratino grande" style:background={colore(app.meta, g.evento.tag_id)}></i>
        <span class="nome">{g.evento.title}</span>
        <span class="stato" class:scegli={!g.mio && !g.pieno}>
          {g.mio ? t('Sei in {data}', { data: data(g.mio.starts_at) }) : g.pieno ? t('Posti finiti') : t('Scegli il turno')}
        </span>
        <Icona nome="destra" size={16} />
      </a>
    {/each}
  </section>
{/if}

<style>
  section { display: flex; flex-direction: column; }
  h2 { padding-bottom: 4px; }
  a { display: flex; align-items: center; gap: 8px; min-height: 48px; border-bottom: 1px solid var(--filetto); }
  .quadratino { flex: none; }
  .nome { flex: 1; min-width: 0; font-family: var(--font-titoli); font-size: var(--t-2xl); line-height: 1.1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .stato { flex: none; font-size: var(--t-s); color: var(--inchiostro-2); }
  .scegli { color: var(--accento); font-weight: 600; }
</style>
