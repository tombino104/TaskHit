<!-- Quello che riguarda la classe, separato dalle voci personali del profilo (#80). -->
<script lang="ts">
  import { t } from '../i18n';
  import Icona from '../ui/Icona.svelte';
  import { app } from '../store.svelte';
  import { nomeImpostazioni } from '../events';
  import { gruppiDiLavoro } from '../lavori';
  import { disponibile, visibile } from '../plugins';

  const utente = $derived(app.utente!);
  const admin = $derived(utente.role === 'admin');
  const rappresentante = $derived(utente.role === 'rappresentante');
  const classe = $derived(app.meta?.groups.find((g) => g.mine && g.kind === 'classe'));
  const lavoriAperti = $derived(gruppiDiLavoro(app.meta).filter((g) => !g.work!.closed).length);
  const pluginAttivi = $derived((['grafico', 'turni'] as const).filter((p) => (admin ? disponibile : visibile)(app.meta, p)).length);
</script>

<div class="schermata con-menu impostazioni">
  <a href="#/profilo" class="torna"><Icona nome="sinistra" size={20} />{t('Profilo')}</a>
  <h1 class="titolo sottolineato">{nomeImpostazioni(utente.role)}</h1>

  <nav aria-label={nomeImpostazioni(utente.role)}>
    {#snippet riga(href: string, titolo: string, valore: string)}
      <a {href}><span class="serif">{titolo}</span><span class="valore">{valore}<Icona nome="destra" size={16} /></span></a>
    {/snippet}
    {#if rappresentante}
      {@render riga('#/persone', t('Gestione classe'), app.meta?.pending ? t('{n} in attesa', { n: app.meta.pending }) : t('Inviti e gruppi'))}
    {/if}
    {#if !admin && classe}
      {@render riga('#/classe', t('Compagni di classe'), classe.members.length === 1 ? t('1 persona') : t('{n} persone', { n: classe.members.length }))}
    {/if}
    {#if !admin && (rappresentante || gruppiDiLavoro(app.meta).length)}
      {@render riga('#/lavori', t('Gruppi di lavoro'), lavoriAperti ? lavoriAperti === 1 ? t('1 aperto') : t('{n} aperti', { n: lavoriAperti }) : t('Nessuno aperto'))}
    {/if}
    {#if !admin}
      {@render riga('#/materie', rappresentante ? t('Materie e tipi') : t('Le mie sezioni'), t('Modifica'))}
    {/if}
    {@render riga('#/plugin', t('Plugin'), !pluginAttivi ? t('Nessuno attivo') : pluginAttivi === 1 ? t('1 attivo') : t('{n} attivi', { n: pluginAttivi }))}
  </nav>
</div>

<style>
  nav { display: flex; flex-direction: column; }
  nav a { display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 52px; border-bottom: 1px solid var(--filetto); }
  .titolo { font-size: clamp(42px, 12vw, 54px); }
  .serif { font-size: var(--t-2xl); }
  .valore { display: flex; align-items: center; gap: 6px; font-size: var(--t-s); color: var(--attenuato); }
</style>
