<script lang="ts">
  import { frecce } from '../frecce';
  import { passwordDebole } from '../password-debole';
  import { t } from '../i18n';
  // Password dimenticata: con la chiave di recupero, oppure con un codice dell'admin.
  import ChiaveRecupero from '../ui/ChiaveRecupero.svelte';
  import Lingue from '../ui/Lingue.svelte';
  import { accedi, app, avvisa, messaggio, recuperaConChiave, reimpostaConCodice } from '../store.svelte';
  import { sostituisci } from '../router.svelte';

  let strada = $state<'chiave' | 'codice'>('chiave');
  let nome = $state('');
  let cognome = $state('');
  let vecchio = $state(false);
  let username = $state('');
  let chiave = $state('');
  let codice = $state('');
  let password = $state('');
  let password2 = $state('');
  let capito = $state(false);
  let errore = $state('');
  let occupato = $state(false);
  /** La chiave di recupero nata dal codice dell'admin: si mostra prima di entrare. */
  let nuovaChiave = $state('');

  const chi = () => (vecchio ? username.trim() : `${nome.trim()} ${cognome.trim()}`);

  async function entra() {
    try {
      await accedi(chi(), password);
      password = password2 = '';
      avvisa(t('Password cambiata.'));
      sostituisci('oggi');
    } catch (e) {
      // La password è cambiata, ma l'account può essere sospeso o in attesa.
      avvisa(messaggio(e));
      sostituisci('accesso');
    }
  }

  async function invia(ev: SubmitEvent) {
    ev.preventDefault(); errore = '';
    if (password.length < 10) { errore = t('La password deve avere almeno 10 caratteri.'); return; }
    { const debole = passwordDebole(password); if (debole) { errore = debole; return; } }
    if (password !== password2) { errore = t('Le password non coincidono.'); return; }
    occupato = true;
    try {
      if (strada === 'chiave') {
        await recuperaConChiave(chi(), chiave, password);
        chiave = '';
        await entra();
      } else {
        nuovaChiave = await reimpostaConCodice(chi(), codice, password);
        codice = '';
      }
    } catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }
</script>

{#if nuovaChiave}
  <ChiaveRecupero chiave={nuovaChiave} onfatto={() => { nuovaChiave = ''; void entra(); }} />
{:else}
  <div class="schermata recupero">
    <div class="testa">
      <span class="marchio">TaskHit</span>
      <span class="dato">{app.online ? t('Recupero') : t('Offline')}</span>
    </div>
    <header>
      <h1>{t('Nuova password')}</h1>
      <p class="lede">{strada === 'chiave'
        ? t('Con la chiave di recupero scegli una password nuova e tieni i tuoi eventi privati.')
        : t('Se hai perso anche la chiave, chiedi un codice all\'admin. Vale 24 ore.')}</p>
    </header>

    <div role="radiogroup" {@attach frecce} aria-label={t('Come recuperare')} class="strade">
      <button type="button" role="radio" class="scelta" aria-checked={strada === 'chiave'} onclick={() => { strada = 'chiave'; errore = ''; }}>{t('Ho la chiave')}</button>
      <button type="button" role="radio" class="scelta" aria-checked={strada === 'codice'} onclick={() => { strada = 'codice'; errore = ''; }}>{t('Ho un codice dell\'admin')}</button>
    </div>

    <form onsubmit={invia}>
      {#if vecchio}
        <label class="campo"><span class="dato">{t('Nome utente')}</span><input class="mono" bind:value={username} required minlength="3" maxlength="32" autocomplete="username" autocapitalize="none" spellcheck="false" /></label>
      {:else}
        <label class="campo"><span class="dato">{t('Nome')}</span><input bind:value={nome} required maxlength="40" autocomplete="given-name" /></label>
        <label class="campo"><span class="dato">{t('Cognome')}</span><input bind:value={cognome} required maxlength="40" autocomplete="family-name" /></label>
      {/if}
      {#if strada === 'chiave'}
        <label class="campo"><span class="dato">{t('Chiave di recupero')}</span><input class="mono" bind:value={chiave} required autocomplete="off" autocapitalize="characters" spellcheck="false" placeholder="XXXX-XXXX-…" /></label>
      {:else}
        <label class="campo"><span class="dato">{t('Codice dell\'admin')}</span><input class="mono" bind:value={codice} required autocomplete="off" autocapitalize="characters" spellcheck="false" placeholder="XXX-XXX-XXX" /></label>
      {/if}
      <label class="campo"><span class="dato">{t('Nuova password')}</span><input type="password" bind:value={password} required autocomplete="new-password" placeholder={t('Almeno 10 caratteri')} /></label>
      <label class="campo"><span class="dato">{t('Ripeti password')}</span><input type="password" bind:value={password2} required autocomplete="new-password" /></label>
      {#if strada === 'codice'}
        <label class="spunta"><input type="checkbox" bind:checked={capito} required /><span>{t('Ho capito: i miei eventi privati e il compleanno vengono cancellati, perché senza la chiave non si possono leggere.')}</span></label>
      {/if}
      {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
      <button class="pulsante pieno grande" disabled={occupato || !app.online} aria-busy={occupato}>{occupato ? t('Derivo le chiavi…') : t('Cambia password')}</button>
    </form>

    <a href="#/accesso" class="collegamento">{t('Torna all\'accesso')}</a>
    <button type="button" class="collegamento vecchio" onclick={() => { vecchio = !vecchio; errore = ''; }}>{vecchio ? t('Entra con nome e cognome') : t('Avevi un nome utente?')}</button>
    <Lingue />
  </div>
{/if}

<style>
  .recupero { max-width: 480px; }
  .testa { display: flex; align-items: baseline; justify-content: space-between; border-bottom: 1px solid var(--inchiostro); padding-bottom: 12px; }
  header { display: flex; flex-direction: column; gap: 8px; padding-top: 12px; }
  h1 { font-size: var(--t-5xl); line-height: .98; text-wrap: balance; }
  .strade { display: flex; flex-wrap: wrap; gap: 6px; }
  form { display: flex; flex-direction: column; gap: 16px; }
  form .pulsante { margin-top: 6px; }
  .spunta { display: flex; align-items: flex-start; gap: 8px; font-size: var(--t-m); }
  .collegamento { align-self: center; }
  .vecchio { margin-top: -14px; color: var(--attenuato); }
</style>
