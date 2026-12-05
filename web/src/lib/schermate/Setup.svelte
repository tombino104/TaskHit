<script lang="ts">
  import { passwordDebole } from '../password-debole';
  import { t } from '../i18n';
  // Prima configurazione in quattro passi. Il primo crea l'admin; gli altri si possono rivedere in seguito.
  import ChiaveRecupero from '../ui/ChiaveRecupero.svelte';
  import Icona from '../ui/Icona.svelte';
  import Interruttore from '../ui/Interruttore.svelte';
  import NuovoGruppo from '../ui/NuovoGruppo.svelte';
  import { api, type Invito, type Kdf, type StatoAdmin } from '../api';
  import { app, avvisa, messaggio, preparaChiavi, sincronizza, usaChiave } from '../store.svelte';
  import { codiceLeggibile, linkInvito } from '../inviti';
  import { sostituisci } from '../router.svelte';

  let { kdf, onfine }: { kdf: Kdf | null; onfine: () => void } = $props();

  let passo = $state(1);
  let chiave = $state('');
  let errore = $state('');
  let occupato = $state(false);
  /** Allegati che il backup appena ripristinato non ha riportato. */
  let mancanti = $state(0);
  function entra() { sostituisci('accesso'); location.reload(); }

  // Passo 1
  let nome = $state('');
  let cognome = $state('');
  let password = $state('');
  let password2 = $state('');
  // Passo 2
  const anno = new Date().getMonth() >= 7 ? new Date().getFullYear() : new Date().getFullYear() - 1;
  let istanza = $state('TaskHit');
  let indirizzo = $state(location.protocol === 'https:' ? location.origin : '');
  let annoScolastico = $state(`${anno}/${String(anno + 1).slice(2)}`);
  let fuso = $state(Intl.DateTimeFormat().resolvedOptions().timeZone);
  // Passi 3-4
  let inviti = $state<Invito[]>([]);
  let stato = $state<StatoAdmin | null>(null);
  let nuovoGruppo = $state(false);

  const PASSI = [
    [t('Crea l’account admin'), t('L’admin gestisce solo la parte tecnica: utenti, gruppi, plugin e backup. Non fa parte della classe.')],
    [t('Dai un nome alla tua istanza'), t('Niente è scritto nel codice: tutto quello che imposti qui si può cambiare dopo.')],
    [t('Classi e gruppi'), t('Le classi le crei tu; i rappresentanti potranno aggiungere gruppi al loro interno. Gli eventi pubblici arrivano a chi fa parte del gruppo.')],
    [t('Sicurezza e backup'), t('Lo stato reale di questo server. Le impostazioni di sicurezza stanno in config.toml.')],
  ] as const;

  async function creaAdmin() {
    if (password.length < 10) throw new Error(t('La password deve avere almeno 10 caratteri.'));
    { const debole = passwordDebole(password); if (debole) throw new Error(debole); }
    if (password !== password2) throw new Error(t('Le password non coincidono.'));
    const k = await preparaChiavi(password, kdf ?? undefined);
    const res = await api.setup({ first_name: nome, last_name: cognome, ...k.account });
    await usaChiave(k.dek, { username: res.user.username, kdf_salt: k.kdf_salt, kdf: kdf!, wrapped_key: k.account.wrapped_key });
    password = password2 = '';
    chiave = k.recupero;
    await sincronizza();
  }

  /** Al posto di un'installazione nuova: si riparte da un backup scaricato in precedenza. */
  async function daBackup(ev: Event) {
    const input = ev.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    errore = ''; occupato = true;
    try {
      const { missing } = await api.ripristinaAlPrimoAvvio(file);
      // Prima di andare avanti si dice che cosa non è tornato.
      if (missing) { mancanti = missing; occupato = false; return; }
      entra();
    } catch (e) { errore = messaggio(e); occupato = false; }
  }

  async function caricaInviti() {
    inviti = (await api.inviti()).invites;
    // Ogni gruppo ha subito il suo codice.
    const senza = app.meta?.groups.filter((g) => !inviti.some((i) => i.group_id === g.id)) ?? [];
    if (senza.length) {
      for (const g of senza) await api.creaInvito(g.id);
      inviti = (await api.inviti()).invites;
    }
  }

  async function avanti(ev: SubmitEvent) {
    ev.preventDefault(); errore = ''; occupato = true;
    try {
      if (passo === 1) { await creaAdmin(); passo = 2; }
      else if (passo === 2) {
        await api.salvaImpostazioni({ instance_name: istanza, public_url: indirizzo.trim(), school_year: annoScolastico, timezone: fuso });
        await sincronizza(); await caricaInviti(); passo = 3;
      } else if (passo === 3) { stato = await api.statoAdmin(); passo = 4; }
      else onfine();
    } catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }

  async function copia(code: string) {
    const link = linkInvito(indirizzo.trim(), code);
    try { await navigator.clipboard.writeText(link); avvisa(t('Link copiato.')); } catch { avvisa(link); }
  }

</script>

{#if chiave}
  <ChiaveRecupero {chiave} onfatto={() => (chiave = '')} />
{:else}
  <div class="pagina" data-non-ricaricare>
    <div class="schermata setup">
      <div class="testa">
        <span class="marchio">TaskHit</span>
        <span class="dato">{t('Prima configurazione')}</span>
      </div>

      <div class="avanzamento">
        <div aria-hidden="true">{#each [1, 2, 3, 4] as i (i)}<i class:fatto={i <= passo}></i>{/each}</div>
        <span class="dato">{t('Passo {n} di 4', { n: passo })}</span>
      </div>

      <header>
        <h1>{PASSI[passo - 1]![0]}</h1>
        <p class="lede">{PASSI[passo - 1]![1]}</p>
      </header>

      <form id="passo" onsubmit={avanti}>
        {#if passo === 1}
          <label class="campo"><span class="dato">{t('Nome')}</span><input bind:value={nome} required maxlength="40" autocomplete="given-name" /></label>
          <label class="campo"><span class="dato">{t('Cognome')}</span><input bind:value={cognome} required maxlength="40" autocomplete="family-name" />
            <span class="nota">{t('Entrerai con nome, cognome e password. Se sei anche in classe, l’account admin deve avere un nome diverso da quello da alunno.')}</span></label>
          <label class="campo"><span class="dato">{t('Password')}</span><input type="password" bind:value={password} required autocomplete="new-password" placeholder={t('Almeno 10 caratteri')} />
            <span class="nota">{t('Non lascia mai questo dispositivo. Nemmeno chi gestisce il server può leggerla.')}</span></label>
          <label class="campo"><span class="dato">{t('Ripeti password')}</span><input type="password" bind:value={password2} required autocomplete="new-password" /></label>
        {:else if passo === 2}
          <label class="campo"><span class="dato">{t('Nome istanza')}</span><input bind:value={istanza} maxlength="200" /></label>
          <label class="campo"><span class="dato">{t('Indirizzo pubblico')}</span><input class="mono" type="url" bind:value={indirizzo} maxlength="200" placeholder="https://" />
            <span class="nota">{t('L’indirizzo del tunnel Cloudflare, usato nei link di invito.')}</span></label>
          <label class="campo"><span class="dato">{t('Anno scolastico')}</span><input class="mono" bind:value={annoScolastico} maxlength="200" /></label>
          <label class="campo"><span class="dato">{t('Fuso orario')}</span><input class="mono" bind:value={fuso} maxlength="200" /></label>
        {:else if passo === 3}
          <div>
            <ul class="elenco">
              {#each app.meta?.groups ?? [] as g (g.id)}
                <li><span class="serif grande">{g.name}</span><span class="dato tenue">{g.kind}</span></li>
              {/each}
            </ul>
            <button type="button" class="pulsante tratteggiato aggiungi" onclick={() => (nuovoGruppo = true)}>{t('+ Aggiungi classe o gruppo')}</button>
            <p class="nota dopo">{t('Gli eventi li gestiscono i rappresentanti: quando i compagni sono entrati, assegna il ruolo in Persone. Se sei anche tu in classe, crea un secondo account con il codice invito.')}</p>
            {#each inviti as i (i.id)}
              <div class="riquadro">
                <span class="dato">{t('Codice invito')} {app.meta?.groups.find((g) => g.id === i.group_id)?.name}</span>
                <span class="codice"><span>{codiceLeggibile(i.code)}</span><button type="button" class="collegamento" onclick={() => copia(i.code)}>{t('Copia')}</button></span>
                <span class="nota">{t('Scade tra 7 giorni. Chi entra con il codice è Alunno e lo confermi tu; i ruoli li cambi dopo.')}</span>
              </div>
            {/each}
          </div>
        {:else if stato}
          <div>
            <Interruttore nome={t('Dati cifrati sul disco')} descrizione={stato.encrypted_at_rest ? t('Il database è cifrato con SQLCipher') : t('Questa build non cifra il database; gli eventi privati restano cifrati')} attivo={stato.encrypted_at_rest} disabilitato />
            <Interruttore nome={t('Protezione da abusi')} descrizione={t('Al massimo {n} tentativi di accesso al minuto per utente', { n: stato.login_attempts_per_minute })} attivo disabilitato />
            <Interruttore nome={t('Origine bloccata sul tunnel')} descrizione={stato.origin_pinned ? t('Le modifiche arrivano solo dall’indirizzo pubblico') : t('Imposta TASKHIT_PUBLIC_URL per attivarla')} attivo={stato.origin_pinned} disabilitato />
            <div class="backup"><span class="voce"><span>{t('Backup automatici')}</span><span class="nota">{t('Attivi: ogni notte alle 03:00, conservando gli ultimi 14. Li cambi in Profilo, Backup.')}</span></span></div>
          </div>
        {/if}
        {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
        {#if mancanti}
          <div class="mancanti" role="status">
            <p>{t('Backup ripristinato, ma alcuni allegati non si trovano ({n}). Serve un backup «completo», oppure la cartella delle copie scelta nelle impostazioni dell’app prima di ripristinare.', { n: mancanti })}</p>
            <button type="button" class="pulsante pieno" onclick={entra}>{t('Vai all’accesso')}</button>
          </div>
        {:else if passo === 1}
          <label class="collegamento ripristino">{t('Hai un backup? Ripristinalo')}
            <input class="nascosto" type="file" accept=".tar,application/x-tar" disabled={occupato} onchange={daBackup} />
          </label>
        {/if}
      </form>
    </div>

    <footer>
      <div>
        <!-- Dopo la creazione dell'admin non si torna al primo passo. -->
        <button type="button" class="indietro" disabled={passo <= 2 || occupato} onclick={() => { errore = ''; passo--; }}>{t('Indietro')}</button>
        <button form="passo" class="pulsante grande {passo === 4 ? 'accento' : 'pieno'}" disabled={occupato || mancanti > 0} aria-busy={occupato}>
          {#if occupato}{passo === 1 ? t('Derivo le chiavi…') : t('Attendi…')}
          {:else if passo === 4}{t('Apri TaskHit')}
          {:else}{t('Continua')}<Icona nome="avanti" size={18} spessore={1.6} />{/if}
        </button>
      </div>
    </footer>
  </div>

  {#if nuovoGruppo}<NuovoGruppo onclose={() => (nuovoGruppo = false)} onfatto={caricaInviti} />{/if}
{/if}

<style>
  .mancanti { display: flex; flex-direction: column; align-items: flex-start; gap: 12px; }
  .pagina { min-height: 100dvh; display: flex; flex-direction: column; }
  .setup { flex: 1; max-width: 480px; padding-bottom: 28px; }
  .testa { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; }
  .testa .marchio { font-size: var(--t-3xl); }
  .testa .dato { letter-spacing: .1em; }
  .avanzamento { display: flex; flex-direction: column; gap: 8px; }
  .avanzamento div { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 4px; }
  .avanzamento i { height: 3px; background: var(--filetto); }
  .avanzamento i.fatto { background: var(--inchiostro); }
  header { display: flex; flex-direction: column; gap: 8px; }
  h1 { font-size: var(--t-5xl); line-height: .98; text-wrap: balance; }
  form { display: flex; flex-direction: column; gap: 16px; }
  .campo .nota { font-size: var(--t-s); padding-top: 4px; }
  .elenco > li { min-height: 54px; }
  .grande.serif { font-size: var(--t-3xl); }
  .aggiungi { width: 100%; margin-top: 12px; min-height: 44px; }
  .dopo { margin-top: 12px; }
  .riquadro { margin-top: 16px; padding: 12px 14px; }
  .codice { display: flex; align-items: center; justify-content: space-between; gap: 8px; font-family: var(--font-dati); font-size: var(--t-2xl); letter-spacing: .12em; }
  .codice .collegamento { font-family: var(--font-testo); letter-spacing: 0; }
  .backup { min-height: 56px; display: flex; align-items: center; border-bottom: 1px solid var(--filetto); }
  footer { position: sticky; bottom: 0; background: var(--sfondo); border-top: 1px solid var(--filetto); }
  footer div { max-width: 480px; margin: 0 auto; display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 14px 24px calc(18px + var(--basso)); }
  footer .pulsante { flex: 1; max-width: 220px; }
  .indietro { min-height: 52px; padding: 0 6px; font-size: var(--t-b); }
  .ripristino { align-self: center; cursor: pointer; }
  .ripristino:focus-within { outline: 2px solid var(--accento); outline-offset: 2px; }
</style>
