<script lang="ts">
  import { t } from './lib/i18n';
  import { onMount } from 'svelte';
  import { scivola, sfuma } from './lib/anima';
  import { api, ApiError, type Kdf } from './lib/api';
  import { cachedThemes } from './lib/theme';
  import { app, caricaTemi, messaggio, riapplicaTema, riprendi, sincronizza } from './lib/store.svelte';
  import { rotta, sostituisci } from './lib/router.svelte';
  import Barra from './lib/ui/Barra.svelte';
  import Menu from './lib/ui/Menu.svelte';
  import Accesso from './lib/schermate/Accesso.svelte';
  import Setup from './lib/schermate/Setup.svelte';
  import Oggi from './lib/schermate/Oggi.svelte';
  import Calendario from './lib/schermate/Calendario.svelte';
  import Evento from './lib/schermate/Evento.svelte';
  import ModificaEvento from './lib/schermate/ModificaEvento.svelte';
  import ComponiTurni from './lib/schermate/ComponiTurni.svelte';
  import Inbox from './lib/schermate/Inbox.svelte';
  import Dispositivi from './lib/schermate/Dispositivi.svelte';
  import Profilo from './lib/schermate/Profilo.svelte';
  import Aspetto from './lib/schermate/Aspetto.svelte';
  import ImpostaNotifiche from './lib/schermate/ImpostaNotifiche.svelte';
  import Plugin from './lib/schermate/Plugin.svelte';
  import Orario from './lib/schermate/Orario.svelte';
  // L'editor pesa: le note si scaricano la prima volta che si aprono (il service worker le tiene comunque).
  import './lib/note/note.svelte';
  const schermataNote = () => import('./lib/schermate/Note.svelte');
  const schermataNota = () => import('./lib/schermate/Nota.svelte');
  import Impostazioni from './lib/schermate/Impostazioni.svelte';
  import Persone from './lib/schermate/Persone.svelte';
  import Backup from './lib/schermate/Backup.svelte';
  import Cerca from './lib/schermate/Cerca.svelte';
  import Lavori from './lib/schermate/Lavori.svelte';
  import Classe from './lib/schermate/Classe.svelte';
  import Materie from './lib/schermate/Materie.svelte';
  import CambiaNome from './lib/schermate/CambiaNome.svelte';
  import BandaOffline from './lib/ui/BandaOffline.svelte';
  import ComponiLavori from './lib/schermate/ComponiLavori.svelte';
  import ServeHttps from './lib/schermate/ServeHttps.svelte';
  import Novita from './lib/ui/Novita.svelte';
  import NomeCambiato from './lib/ui/NomeCambiato.svelte';
  import TiraPerRicaricare from './lib/ui/TiraPerRicaricare.svelte';

  /** Ogni quanto si ricontrolla il server mentre l'app è visibile. */
  const INTERVALLO = 60_000;
  const ATTESA_RITORNO = 15_000;

  /** In HTTP, fuori da localhost, manca WebCrypto: l'app non può funzionare. */
  const cifraturaDisponibile = globalThis.crypto?.subtle !== undefined;

  let fase = $state<'caricamento' | 'setup' | 'pronta'>('caricamento');
  let kdf = $state<Kdf | null>(null);
  let errore = $state('');

  async function aggiorna() {
    if (fase !== 'pronta' || !app.utente || document.visibilityState !== 'visible') return;
    try { await sincronizza(); } catch { /* si riprova al giro successivo */ }
  }

  /** Con il server assente si ricontrolla spesso, anche dalla pagina di accesso. */
  async function riprova() {
    if (fase !== 'pronta' || document.visibilityState !== 'visible') return;
    if (app.utente) return aggiorna();
    try {
      const st = await api.setupStatus();
      kdf = st.kdf;
      if (st.needs_setup) fase = 'setup';
    } catch { /* ancora assente */ }
  }

  onMount(() => {
    const su = () => { app.rete = true; void riprova(); };
    const giu = () => { app.rete = false; app.online = false; };
    const scuro = matchMedia('(prefers-color-scheme: dark)');
    addEventListener('online', su); addEventListener('offline', giu);
    document.addEventListener('visibilitychange', aggiorna);
    document.addEventListener('visibilitychange', riapplicaTema);
    scuro.addEventListener('change', riapplicaTema);
    const timer = setInterval(aggiorna, INTERVALLO);
    const cambioOra = setInterval(() => { if (app.preferenze.modo === 'orari') riapplicaTema(); }, 30_000);
    const ritorno = setInterval(() => { if (!app.online) void riprova(); }, ATTESA_RITORNO);
    // I temi salvati valgono subito: con il server assente l'avvio non deve aspettarli.
    app.temi = cachedThemes();
    riapplicaTema();
    (async () => {
      void caricaTemi();
      if (!cifraturaDisponibile) return;
      try {
        const st = await api.setupStatus();
        kdf = st.kdf;
        if (st.needs_setup) { fase = 'setup'; return; }
      } catch (e) {
        // Server assente: lo dice la banda in alto, e si prova con la copia sul dispositivo.
        if (!(e instanceof ApiError && e.status === 0)) errore = messaggio(e);
      }
      await riprendi();
      fase = 'pronta';
    })();
    return () => {
      removeEventListener('online', su); removeEventListener('offline', giu);
      document.removeEventListener('visibilitychange', aggiorna);
      document.removeEventListener('visibilitychange', riapplicaTema);
      scuro.removeEventListener('change', riapplicaTema);
      clearInterval(timer);
      clearInterval(cambioOra);
      clearInterval(ritorno);
    };
  });

  // Il parametro di derivazione serve anche se l'app è partita offline.
  $effect(() => {
    if (fase === 'pronta' && !app.utente && !kdf && app.online) api.setupStatus().then((s) => (kdf = s.kdf)).catch(() => {});
  });

  // L'admin gestisce l'impianto e non ha un calendario: le due parti dell'app non si sovrappongono.
  const COMUNI = ['profilo', 'impostazioni', 'aspetto', 'plugin', 'dispositivi'];
  const DELLA_CLASSE = [...COMUNI, 'oggi', 'calendario', 'evento', 'nuovo', 'turni', 'modifica', 'inbox', 'approvazioni', 'cerca', 'lavori', 'classe', 'orario', 'materie', 'notifiche', 'note', 'nota'];
  const DELL_ADMIN = [...COMUNI, 'persone', 'backup'];
  const admin = $derived(app.utente?.role === 'admin');
  const permessa = $derived((admin ? DELL_ADMIN : DELLA_CLASSE).includes(rotta.nome)
    || (rotta.nome === 'persone' && app.utente?.role === 'rappresentante'));
  // La barra in basso c'è ovunque, tranne dove si compila qualcosa o si guarda un evento solo.
  const SENZA_BARRA = ['evento', 'nuovo', 'modifica', 'turni', 'nota'];
  const conMenu = $derived(permessa && !SENZA_BARRA.includes(rotta.nome) && !(rotta.nome === 'lavori' && rotta.arg));
  $effect(() => { if (fase === 'pronta' && app.utente && !permessa) sostituisci(admin ? 'persone' : 'oggi'); });
  // Le approvazioni sono una scheda dell'Inbox: il vecchio indirizzo (usato dalle notifiche) porta lì.
  $effect(() => { if (fase === 'pronta' && app.utente && !admin && rotta.nome === 'approvazioni') sostituisci('inbox/approvazioni'); });

  /** L'ordine delle sezioni nei menù: decide da che parte entra la pagina. */
  const ORDINE = ['oggi', 'calendario', 'orario', 'note', 'cerca', 'inbox', 'lavori', 'persone', 'backup', 'profilo', 'impostazioni'];
  let contenuto = $state<HTMLElement>();
  let paginaPrima = '';
  $effect(() => {
    const nome = rotta.nome, el = contenuto;
    const prima = paginaPrima;
    paginaPrima = nome;
    if (!el || !prima || prima === nome) return;
    const a = ORDINE.indexOf(prima), b = ORDINE.indexOf(nome);
    sfuma(el.querySelectorAll(':scope > .schermata, :scope > .dettaglio'));
    if (a >= 0 && b >= 0) scivola(el.querySelectorAll(':scope > .schermata'), b > a ? 1 : -1);
  });
</script>

{#if !cifraturaDisponibile}
  <main><ServeHttps /></main>
{:else if fase === 'caricamento'}
  <main class="schermata"><span class="marchio">TaskHit</span><p class="dato" role="status">{t('Caricamento…')}</p></main>
{:else if fase === 'setup'}
  <main><Setup {kdf} onfine={() => { sostituisci('oggi'); fase = 'pronta'; }} /></main>
{:else if !app.utente}
  <main><BandaOffline onriprova={riprova} /><Accesso {kdf} {errore} /></main>
{:else if app.meta && (app.utente.rename_request || app.utente.first_name === null)}
  <main><BandaOffline onriprova={riprova} /><CambiaNome /></main>
{:else if app.meta}
  <div class="app">
    <Barra />
    <main bind:this={contenuto}>
      <BandaOffline onriprova={riprova} />
      {#if !permessa}<!-- si sta passando alla pagina giusta -->
      {:else if rotta.nome === 'oggi'}<Oggi />
      {:else if rotta.nome === 'calendario'}<Calendario />
      {:else if rotta.nome === 'evento'}<Evento />
      {:else if rotta.nome === 'nuovo' || rotta.nome === 'modifica'}
        <!-- Si ricrea anche quando l'evento da modificare diventa leggibile (dopo lo sblocco). -->
        {#key `${rotta.nome}/${rotta.arg}/${app.eventi.some((e) => e.id === rotta.arg)}`}<ModificaEvento />{/key}
      {:else if rotta.nome === 'turni'}{#key rotta.arg}<ComponiTurni />{/key}
      {:else if rotta.nome === 'inbox'}<Inbox />
      {:else if rotta.nome === 'profilo'}<Profilo />
      {:else if rotta.nome === 'aspetto'}<Aspetto />
      {:else if rotta.nome === 'notifiche'}<ImpostaNotifiche />
      {:else if rotta.nome === 'plugin'}<Plugin />
      {:else if rotta.nome === 'impostazioni'}<Impostazioni />
      {:else if rotta.nome === 'dispositivi'}<Dispositivi />
      {:else if rotta.nome === 'persone'}<Persone />
      {:else if rotta.nome === 'backup'}<Backup />
      {:else if rotta.nome === 'cerca'}<Cerca />
      {:else if rotta.nome === 'classe'}<Classe />
      {:else if rotta.nome === 'orario'}<Orario />
      {:else if rotta.nome === 'materie'}<Materie />
      {:else if rotta.nome === 'note'}{#await schermataNote() then { default: Note }}<Note />{/await}
      {:else if rotta.nome === 'nota'}{#await schermataNota() then { default: Nota }}{#key rotta.arg}<Nota />{/key}{/await}
      {:else if rotta.nome === 'lavori' && rotta.arg && app.utente.role === 'rappresentante'}
        {#key rotta.arg}<ComponiLavori quale={rotta.arg} />{/key}
      {:else if rotta.nome === 'lavori'}<Lavori />
      {/if}
    </main>
    {#if conMenu}<Menu />{/if}
    {#if app.utente.renamed_from}<NomeCambiato />
    {:else if !admin}{#key app.utente.id}<Novita />{/key}{/if}
  </div>
{/if}

<TiraPerRicaricare />

<div class="avviso" role="status" aria-live="polite">{#if app.avviso}<p>{app.avviso}</p>{/if}</div>

<style>
  .app { display: flex; min-height: 100dvh; }
  /* Una pagina che entra di lato non deve allargare lo schermo: sul telefono si vedrebbe una striscia colorata. */
  .app main { flex: 1; min-width: 0; overflow-x: clip; }
  .avviso { position: fixed; z-index: 30; left: 16px; right: 16px; bottom: calc(96px + var(--basso)); display: flex; justify-content: center; pointer-events: none; }
  .avviso p { max-width: 480px; padding: 12px 16px; background: var(--inchiostro); color: var(--sfondo); font-size: var(--t-m); overflow-wrap: anywhere; pointer-events: auto; }
  @media (prefers-reduced-motion: no-preference) { .avviso p { animation: sale .22s ease-out; } }
  @keyframes sale { from { opacity: 0; translate: 0 12px; } }
</style>
