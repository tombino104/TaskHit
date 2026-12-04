<script lang="ts">
  import { passwordDebole } from '../password-debole';
  import { notifiche } from '../notifiche.svelte';
  import { t } from '../i18n';
  import Avatar from '../ui/Avatar.svelte';
  import Foglio from '../ui/Foglio.svelte';
  import Icona from '../ui/Icona.svelte';
  import Sblocco from '../ui/Sblocco.svelte';
  import ChiaveRecupero from '../ui/ChiaveRecupero.svelte';
  import { api } from '../api';
  import { app, avvisa, cambiaPassword, esci, leggiProfilo, nonInviati, nuovaChiaveRecupero, messaggio, salvaProfilo, sincronizza, type Profilo } from '../store.svelte';
  import { NOMI_RUOLO } from '../events';
  import { riduciFoto } from '../foto';
  import { daChiave, mese, momento } from '../dates';

  const utente = $derived(app.utente!);
  const admin = $derived(utente.role === 'admin');
  const mieiGruppi = $derived(app.meta?.groups.filter((g) => g.mine) ?? []);
  const classe = $derived(mieiGruppi.find((g) => g.kind === 'classe')?.name);

  let profilo = $state<Profilo | null>({});
  $effect(() => {
    void app.sbloccato; void app.utente?.profile_blob;
    leggiProfilo().then((p) => (profilo = p));
  });
  const compleanno = $derived(
    profilo === null ? t('Bloccato') : profilo.compleanno ? `${daChiave(profilo.compleanno).getDate()} ${mese(daChiave(profilo.compleanno))}` : t('Non indicato'),
  );
  const nomeTema = $derived(app.preferenze.modo === 'sistema' ? t('Sistema') : app.preferenze.modo === 'orari' ? t('Orari') : app.preferenze.modo === 'chiaro' ? t('Chiaro') : t('Scuro'));

  let foglio = $state<'' | 'modifica' | 'privacy' | 'password' | 'recupero' | 'esci'>('');
  let sblocco = $state(false);
  let nome = $state('');
  let cognome = $state('');
  let data = $state('');
  let errore = $state('');
  let occupato = $state(false);

  /** Uscendo gli eventi non ancora inviati si perdono: prima lo si dice. */
  let daPerdere = $state(0);
  function chiediUscita() {
    daPerdere = nonInviati();
    if (daPerdere) foglio = 'esci'; else void esci();
  }
  function apriModifica() {
    nome = utente.first_name ?? ''; cognome = utente.last_name ?? ''; data = profilo?.compleanno ?? ''; errore = ''; foglio = 'modifica';
  }
  async function salva(ev: SubmitEvent) {
    ev.preventDefault(); errore = ''; occupato = true;
    try {
      // Se il profilo cifrato non è leggibile, si cambia solo il nome e il resto non viene toccato.
      await salvaProfilo(admin || !utente.first_name || utente.rename_request ? { first_name: nome, last_name: cognome } : {}, profilo === null || !app.sbloccato ? null : { ...profilo, compleanno: data || undefined });
      foglio = ''; avvisa(t('Profilo aggiornato.'));
    } catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }
  // --- Password e chiave di recupero ---
  let attuale = $state('');
  let nuova = $state('');
  let ripetuta = $state('');
  let chiave = $state('');
  function apriAccesso(quale: 'password' | 'recupero') { attuale = nuova = ripetuta = errore = ''; foglio = quale; }
  async function salvaPassword(ev: SubmitEvent) {
    ev.preventDefault(); errore = '';
    if (nuova.length < 10) { errore = t('La password deve avere almeno 10 caratteri.'); return; }
    { const debole = passwordDebole(nuova, utente.display_name); if (debole) { errore = debole; return; } }
    if (nuova !== ripetuta) { errore = t('Le password non coincidono.'); return; }
    occupato = true;
    try {
      await cambiaPassword(attuale, nuova);
      attuale = nuova = ripetuta = ''; foglio = ''; avvisa(t('Password cambiata.'));
    } catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }
  async function creaChiave(ev: SubmitEvent) {
    ev.preventDefault(); errore = ''; occupato = true;
    try { chiave = await nuovaChiaveRecupero(attuale); attuale = ''; foglio = ''; scrollTo(0, 0); }
    catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }

  // --- Foto ---
  let caricando = $state(false);
  async function cambiaFoto(ev: Event) {
    const input = ev.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    caricando = true;
    try { await api.salvaFoto(await riduciFoto(file)); await sincronizza(); avvisa(t('Foto aggiornata.')); }
    catch (e) { avvisa(messaggio(e)); } finally { caricando = false; }
  }
  async function togliFoto() {
    try { await api.togliFoto(); await sincronizza(); avvisa(t('Foto tolta.')); }
    catch (e) { avvisa(messaggio(e)); }
  }
</script>

{#if chiave}
  <ChiaveRecupero {chiave} onfatto={() => (chiave = '')} />
{:else}
<div class="schermata con-menu profilo">
  <div class="testa">
    <span class="dato">{t('Profilo')}</span>
    <button type="button" class="collegamento" disabled={!app.online} onclick={apriModifica}>{t('Modifica')}</button>
  </div>

  <section class="identita">
    <div class="foto">
      <Avatar nome={utente.display_name} persona={utente.id} size={108} />
      <label class="scatta" class:ferma={!app.online || caricando}>
        <Icona nome="camera" size={18} spessore={1.6} /><span class="nascosto">{t('Cambia foto profilo')}</span>
        <input class="nascosto" type="file" accept="image/*" disabled={!app.online || caricando} onchange={cambiaFoto} />
      </label>
    </div>
    <div class="chi">
      <h1>{utente.display_name}</h1>
      <div>
        <span class="ruolo">{NOMI_RUOLO[utente.role].toUpperCase()}</span>
        {#if classe}<span>{t('Classe {nome}', { nome: classe })}</span>{/if}
      </div>
    </div>
  </section>

  <dl class="scheda-dati">
    <dt>{t('Foto')}</dt><dd>{#if utente.photo}{admin ? t('Caricata') : t('La vedono i compagni')}<button type="button" class="sblocca" disabled={!app.online} onclick={togliFoto}>{t('Togli')}</button>{:else}<span class="tenue">{caricando ? t('Carico…') : t('Nessuna')}</span>{/if}</dd>
    {#if admin}
      <dt>{t('Compito')}</dt><dd>{t('Gestione del server. Non fa parte della classe.')}</dd>
    {:else}
      <dt>{t('Gruppi')}</dt><dd class:tenue={!mieiGruppi.length}>{mieiGruppi.map((g) => g.name).join(' · ') || t('Nessuno')}</dd>
      <dt>{t('Compleanno')}</dt>
      <dd class:tenue={!profilo?.compleanno}>
        {compleanno}{#if profilo === null}<button type="button" class="sblocca" onclick={() => (sblocco = true)}>{t('Sblocca')}</button>{/if}
      </dd>
    {/if}
  </dl>

  <nav aria-label={t('Impostazioni')}>
    {#snippet riga(href: string, titolo: string, valore: string)}
      <a {href}><span class="serif">{titolo}</span><span class="valore">{valore}<Icona nome="destra" size={16} /></span></a>
    {/snippet}
    {@render riga('#/aspetto', t('Aspetto e tema'), nomeTema)}
    {#if !admin && classe}{@render riga('#/classe', t('Compagni di classe'), t('{n} persone', { n: mieiGruppi.find((g) => g.kind === 'classe')!.members.length }))}{/if}
    {#if !admin}{@render riga('#/notifiche', t('Notifiche'), notifiche.attive ? t('Attive') : t('Disattivate'))}{/if}
    {@render riga('#/dispositivi', t('Dispositivi collegati'), utente.sessions === 1 ? t('1 dispositivo') : t('{n} dispositivi', { n: utente.sessions }))}
    <!-- Su schermo largo Impostazioni è già nella barra laterale. -->
    <div class="solo-telefono">{@render riga('#/impostazioni', t('Impostazioni'), app.meta?.pending && utente.role === 'rappresentante' ? t('{n} in attesa', { n: app.meta.pending }) : '')}</div>
    <button type="button" class="voce-menu" onclick={() => (foglio = 'privacy')}>
      <span class="serif">{t('Privacy e sicurezza')}</span>
      <span class="valore"><Icona nome="destra" size={16} /></span>
    </button>
    <button type="button" class="voce-menu" onclick={chiediUscita}><span class="serif">{t('Esci')}</span></button>
  </nav>

  <p class="piede">TaskHit {__VERSIONE__} · {location.host}<br />
    {t('Ultima sincronizzazione: {quando}', { quando: app.ultimaSync ? momento(app.ultimaSync / 1000) : t('mai') })} · {app.online ? t('dati disponibili offline') : t('sei offline')}</p>
</div>
{/if}

<Sblocco bind:aperto={sblocco} riga={false} />

{#if foglio === 'modifica'}
  <Foglio titolo={t('Modifica profilo')} onclose={() => (foglio = '')}>
    <form onsubmit={salva}>
      {#if admin || !utente.first_name || utente.rename_request}
        <label class="campo"><span class="dato">{t('Nome')}</span><input bind:value={nome} required maxlength="40" autocomplete="given-name" /></label>
        <label class="campo"><span class="dato">{t('Cognome')}</span><input bind:value={cognome} required maxlength="40" autocomplete="family-name" />
          <span class="nota">{t('Se li cambi, entrerai con quelli nuovi.')}</span></label>
      {:else}
        <div class="campo"><span class="dato">{t('Nome e cognome')}</span><span>{utente.display_name}</span>
          <span class="nota">{t('Per cambiarli chiedi a un rappresentante.')}</span></div>
      {/if}
      {#if !admin}
        {#if app.sbloccato && profilo !== null}
          <label class="campo"><span class="dato">{t('Compleanno · cifrato')}</span><input type="date" bind:value={data} /></label>
        {:else}
          <p class="nota">{t('Il compleanno è cifrato:')} <button type="button" class="sblocca" onclick={() => { foglio = ''; sblocco = true; }}>{t('sblocca')}</button> {t('per modificarlo.')}</p>
        {/if}
      {/if}
      {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
      <button class="pulsante pieno grande" disabled={occupato} aria-busy={occupato}>{t('Salva')}</button>
    </form>
  </Foglio>
{:else if foglio === 'privacy'}
  <Foglio titolo={t('Privacy e sicurezza')} onclose={() => (foglio = '')}>
    {#if !admin}
      <dl class="scheda-dati">
        <dt>{t('Privati')}</dt><dd>{t('Cifrati sul dispositivo: il server non li legge.')}</dd>
        <dt>{t('Stato')}</dt><dd>{app.sbloccato ? t('Sbloccati su questo dispositivo') : t('Bloccati')}{#if !app.sbloccato}<button type="button" class="sblocca" onclick={() => { foglio = ''; sblocco = true; }}>{t('Sblocca')}</button>{/if}</dd>
      </dl>
    {/if}
    <button type="button" class="pulsante grande" disabled={!app.online} onclick={() => apriAccesso('password')}>{t('Cambia password')}</button>
    <button type="button" class="pulsante grande" disabled={!app.online} onclick={() => apriAccesso('recupero')}>{t('Nuova chiave di recupero')}</button>
    <p class="nota">{t('La chiave di recupero serve se dimentichi la password. Se non l\'hai salvata, creane una nuova.')}</p>
  </Foglio>
{:else if foglio === 'password'}
  <Foglio titolo={t('Cambia password')} onclose={() => (foglio = '')}>
    <form onsubmit={salvaPassword}>
      <label class="campo"><span class="dato">{t('Password attuale')}</span><input type="password" bind:value={attuale} required autocomplete="current-password" /></label>
      <label class="campo"><span class="dato">{t('Nuova password')}</span><input type="password" bind:value={nuova} required autocomplete="new-password" placeholder={t('Almeno 10 caratteri')} /></label>
      <label class="campo"><span class="dato">{t('Ripeti password')}</span><input type="password" bind:value={ripetuta} required autocomplete="new-password" /></label>
      <p class="nota">{t('Gli altri dispositivi dovranno accedere di nuovo.')}</p>
      {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
      <button class="pulsante pieno grande" disabled={occupato || !app.online} aria-busy={occupato}>{occupato ? t('Derivo le chiavi…') : t('Cambia password')}</button>
    </form>
  </Foglio>
{:else if foglio === 'recupero'}
  <Foglio titolo={t('Nuova chiave di recupero')} onclose={() => (foglio = '')}>
    <p class="lede">{t('La chiave di prima smette di funzionare. La nuova si vede una volta sola.')}</p>
    <form onsubmit={creaChiave}>
      <label class="campo"><span class="dato">{t('Password attuale')}</span><input type="password" bind:value={attuale} required autocomplete="current-password" /></label>
      {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
      <button class="pulsante pieno grande" disabled={occupato || !app.online} aria-busy={occupato}>{occupato ? t('Derivo le chiavi…') : t('Crea la chiave')}</button>
    </form>
  </Foglio>
{:else if foglio === 'esci'}
  <Foglio titolo={t('Esci')} onclose={() => (foglio = '')}>
    <p class="lede">{daPerdere === 1 ? t('C’è 1 evento non ancora inviato: uscendo si perde.') : t('Ci sono {n} eventi non ancora inviati: uscendo si perdono.', { n: daPerdere })}</p>
    <button type="button" class="pulsante pieno grande" onclick={esci}>{t('Esci comunque')}</button>
    <button type="button" class="pulsante grande" onclick={() => (foglio = '')}>{t('Annulla')}</button>
  </Foglio>
{/if}

<style>
  .testa { display: flex; align-items: center; justify-content: space-between; }
  .testa .dato { font-size: var(--t-xs); letter-spacing: .1em; }
  .identita { display: flex; align-items: flex-end; gap: 16px; padding-bottom: 18px; border-bottom: 1px solid var(--inchiostro); }
  .foto { position: relative; flex: none; display: flex; }
  .foto :global(> span) { font-family: var(--font-titoli); font-weight: 400; font-size: var(--t-5xl) !important; }
  .scatta { position: absolute; right: -4px; bottom: -4px; width: 44px; height: 44px; border-radius: 50%; border: 3px solid var(--sfondo); background: var(--inchiostro); color: var(--sfondo); display: flex; align-items: center; justify-content: center; cursor: pointer; }
  .scatta.ferma { opacity: .6; cursor: default; }
  .scatta:focus-within { outline: 2px solid var(--accento); outline-offset: 2px; }
  .chi { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  /* Nome e cognome su due righe, come in una testata. */
  h1 { width: min-content; max-width: 100%; font-size: var(--t-5xl); line-height: .9; overflow-wrap: break-word; }
  .chi div { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; font-size: var(--t-s); color: var(--inchiostro-2); }
  .ruolo { min-height: 24px; padding: 0 8px; display: inline-flex; align-items: center; background: var(--accento); color: var(--su-accento); font-family: var(--font-dati); font-size: var(--t-xs); letter-spacing: .08em; }
  .sblocca { margin-left: 8px; font-size: var(--t-s); color: var(--accento); text-decoration: underline; text-underline-offset: 3px; }
  nav { display: flex; flex-direction: column; }
  nav a, .voce-menu { display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 52px; border-bottom: 1px solid var(--filetto); text-align: left; }
  nav .serif { font-size: var(--t-2xl); }
  .valore { display: flex; align-items: center; gap: 6px; font-size: var(--t-s); color: var(--attenuato); }
  .solo-telefono { display: flex; flex-direction: column; }
  @media (min-width: 900px) { .solo-telefono { display: none; } }
  .piede { font-family: var(--font-dati); font-size: var(--t-xs); letter-spacing: .04em; color: var(--attenuato); line-height: 1.6; overflow-wrap: anywhere; }
  form { display: flex; flex-direction: column; gap: 16px; }
</style>
