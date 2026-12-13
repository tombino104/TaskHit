<!-- Chat dei rappresentanti: una per classe, solo testo, con le menzioni (@). La vedono solo i rappresentanti. -->
<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { t } from '../i18n';
  import { api, ApiError, type MessaggioChat } from '../api';
  import { app, avvisa, chatLetta, messaggio } from '../store.svelte';
  import { indietro, rotta, scambia } from '../router.svelte';
  import { orologio } from '../orologio.svelte';
  import { giornoRelativo, ora, quantoFa } from '../dates';
  import { inserisciMenzione, menzionati, menzioneInCorso, pezzi, suggerimenti } from '../annunci';
  import { chatDisponibili, perGiorno, precedenti, primoNuovo, unisci } from '../chat';
  import Avatar from '../ui/Avatar.svelte';
  import Icona from '../ui/Icona.svelte';

  /** Ogni quanto si chiede se ci sono messaggi nuovi, mentre la pagina è aperta e visibile. */
  const OGNI = 4_000;
  /** Mentre qualcuno scrive si guarda più spesso, così il suo messaggio arriva subito. */
  const OGNI_SE_SCRIVONO = 2_000;
  /** Ogni quanto, al massimo, si dice agli altri «sto scrivendo». */
  const SEGNALE = 3_000;
  const MAX = 2000;

  const chats = $derived(chatDisponibili(app.inbox));
  const rappresentante = $derived(app.utente?.role === 'rappresentante');
  /** Senza classe indicata si apre l'unica chat; con più classi si sceglie. */
  const gruppo = $derived(rotta.arg || (chats.length === 1 ? chats[0]!.group_id : ''));

  let stato = $state<'carica' | 'pronta' | 'assente'>('carica');
  let nome = $state('');
  let membri = $state<{ id: string; name: string }[]>([]);
  let messaggi = $state<MessaggioChat[]>([]);
  let altri = $state(false);
  let nuovoDa = $state<number | undefined>();
  let arrivati = $state(0);
  let caricaPrima = $state(false);
  let errore = $state('');

  let testo = $state('');
  let cursore = $state(0);
  let area = $state<HTMLTextAreaElement>();
  let scelto = $state<number | null>(null);
  let conferma = $state(false);
  let lettoFin = 0;
  let scrivono = $state<{ id: string; name: string }[]>([]);
  let segnalato = 0;

  const io = $derived(app.utente?.id ?? '');
  const altriMembri = $derived(membri.filter((m) => m.id !== io));
  const giorni = $derived(perGiorno(messaggi));
  const inCorso = $derived(menzioneInCorso(testo, cursore));
  const proposti = $derived(inCorso && !altriMembri.some((m) => inCorso.cerca.startsWith(`${m.name} `)) ? suggerimenti(altriMembri, inCorso.cerca) : []);
  const ultimo = $derived(messaggi.filter((m) => m.id > 0).at(-1)?.id ?? 0);

  const vicinoAlFondo = () => innerHeight + scrollY >= document.documentElement.scrollHeight - 140;
  const fondo = (dolce = false) => scrollTo({ top: document.documentElement.scrollHeight, behavior: dolce ? 'smooth' : 'instant' });

  /** Si segna letto solo ciò che si è visto davvero: la pagina è davanti e si è in fondo. */
  function segnaLetto() {
    if (!gruppo || document.visibilityState !== 'visible' || !vicinoAlFondo()) return;
    arrivati = 0;
    if (ultimo > lettoFin) { lettoFin = ultimo; void chatLetta(gruppo, ultimo); }
  }

  async function aggiorna(primaVolta = false) {
    const g = gruppo;
    if (!g || !app.online) return;
    try {
      const p = await api.chat(g);
      if (g !== gruppo) return;
      const giu = primaVolta || vicinoAlFondo();
      const prima = ultimo;
      messaggi = unisci(messaggi, p.messages, p.more);
      nome = p.name; membri = p.members;
      scrivono = p.typing ?? [];
      if (primaVolta) { altri = p.more; nuovoDa = primoNuovo(messaggi, p.read_id); lettoFin = p.read_id; }
      else if (!p.more) altri = false;
      stato = 'pronta';
      await tick();
      if (primaVolta && nuovoDa && messaggi.filter((m) => m.id >= nuovoDa!).length > 4) {
        document.getElementById(`m-${nuovoDa}`)?.scrollIntoView({ block: 'center' });
      } else if (giu) fondo(!primaVolta);
      else arrivati += messaggi.filter((m) => m.id > prima && !m.mine).length;
      segnaLetto();
    } catch (e) {
      if (g !== gruppo) return;
      if (e instanceof ApiError && e.status === 404) stato = 'assente';
      else if (primaVolta && stato === 'carica') { stato = 'pronta'; errore = messaggio(e); }
    }
  }

  // Cambiando chat si riparte da capo.
  $effect(() => {
    void gruppo;
    stato = 'carica'; messaggi = []; altri = false; nuovoDa = undefined; arrivati = 0; errore = ''; scelto = null; lettoFin = 0; scrivono = []; segnalato = 0;
    if (gruppo) untrack(() => void aggiorna(true));
  });
  // Con più classi e nessuna scelta la pagina mostra l'elenco; con una sola si va dritti lì.
  $effect(() => { if (!rotta.arg && chats.length === 1) scambia(`chat/${chats[0]!.group_id}`); });

  onMount(() => {
    let ultimoGiro = 0;
    // Un passo ogni secondo: si chiede al server ogni 4 secondi, o ogni 2 se qualcuno sta scrivendo.
    const giro = setInterval(() => {
      if (document.visibilityState !== 'visible' || Date.now() - ultimoGiro < (scrivono.length ? OGNI_SE_SCRIVONO : OGNI) - 100) return;
      ultimoGiro = Date.now();
      void aggiorna();
    }, 1_000);
    const torna = () => { if (document.visibilityState === 'visible') void aggiorna(); };
    let fermo = 0;
    const scorre = () => { cancelAnimationFrame(fermo); fermo = requestAnimationFrame(segnaLetto); };
    document.addEventListener('visibilitychange', torna);
    addEventListener('scroll', scorre, { passive: true });
    return () => { clearInterval(giro); document.removeEventListener('visibilitychange', torna); removeEventListener('scroll', scorre); };
  });

  async function primaAncora() {
    const primo = messaggi.find((m) => m.id > 0)?.id;
    if (!gruppo || !primo) return;
    caricaPrima = true;
    const alto = document.documentElement.scrollHeight;
    try {
      const p = await api.chatPrecedenti(gruppo, primo);
      messaggi = precedenti(messaggi, p.messages);
      altri = p.more;
      await tick();
      // Lo stesso messaggio resta sotto gli occhi.
      scrollBy({ top: document.documentElement.scrollHeight - alto, behavior: 'instant' });
    } catch (e) { avvisa(messaggio(e)); } finally { caricaPrima = false; }
  }

  function adatta() {
    if (!area) return;
    area.style.height = 'auto';
    area.style.height = `${Math.min(area.scrollHeight, 160)}px`;
  }
  const segui = () => { cursore = area?.selectionStart ?? testo.length; adatta(); };
  /** Mentre si scrive gli altri vedono i puntini: il segnale parte al massimo ogni pochi secondi. */
  function scrivendo() {
    segui();
    if (!gruppo || !testo.trim() || !app.online || Date.now() - segnalato < SEGNALE) return;
    segnalato = Date.now();
    api.staScrivendo(gruppo).catch(() => {});
  }

  async function metti(nuovo: string, dove: number) {
    testo = nuovo; cursore = dove;
    await tick();
    area?.focus(); area?.setSelectionRange(dove, dove); adatta();
  }
  const scegli = (m: { name: string }) => {
    if (!inCorso) return;
    const r = inserisciMenzione(testo, inCorso.da, cursore, m.name);
    void metti(r.testo, r.cursore);
  };
  function chiocciola() {
    const prima = testo.slice(0, cursore);
    const segno = !prima || /\s$/.test(prima) ? '@' : ' @';
    void metti(prima + segno + testo.slice(cursore), prima.length + segno.length);
  }

  async function invia(e?: Event) {
    e?.preventDefault();
    const g = gruppo, scritto = testo.trim();
    if (!g || !scritto || !app.online) return;
    const chi = menzionati(scritto, altriMembri);
    const provvisorio: MessaggioChat = {
      id: -Date.now(), at: Math.floor(Date.now() / 1000), mine: true, author: { id: io, name: app.utente?.display_name ?? '' },
      text: scritto, mentions: altriMembri.filter((m) => chi.includes(m.id)),
    };
    messaggi = [...messaggi, provvisorio];
    testo = ''; cursore = 0; errore = ''; nuovoDa = undefined; segnalato = 0;
    await tick(); adatta(); fondo(true);
    try {
      const { id } = await api.scriviInChat(g, scritto, chi);
      messaggi = messaggi.map((m) => (m.id === provvisorio.id ? { ...m, id } : m));
      lettoFin = Math.max(lettoFin, id);
      void aggiorna();
    } catch (err) {
      messaggi = messaggi.filter((m) => m.id !== provvisorio.id);
      if (!testo) { testo = scritto; await tick(); adatta(); }
      errore = messaggio(err);
    }
  }

  /** Su computer Invio manda e Maiusc+Invio va a capo; sul telefono Invio va a capo. */
  function tasto(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.shiftKey || e.isComposing || !matchMedia('(pointer: fine)').matches) return;
    e.preventDefault();
    if (proposti.length) scegli(proposti[0]!); else void invia();
  }

  async function elimina(m: MessaggioChat) {
    if (!conferma) { conferma = true; return; }
    try {
      await api.eliminaMessaggio(m.id);
      messaggi = messaggi.filter((x) => x.id !== m.id);
      avvisa(t('Messaggio eliminato.'));
    } catch (e) { avvisa(messaggio(e)); } finally { scelto = null; conferma = false; }
  }
  const tocca = (m: MessaggioChat) => {
    if (!m.mine || m.id < 0) return;
    conferma = false;
    scelto = scelto === m.id ? null : m.id;
  };
</script>

{#if !gruppo}
  <div class="schermata con-menu">
    <button type="button" class="torna solo-telefono" onclick={() => indietro('inbox')}><Icona nome="sinistra" size={20} />{t('Indietro')}</button>
    <h1 class="titolo">{t('Chat rappresentanti')}</h1>
    {#if chats.length > 1}
      <p class="lede">{t('Sei rappresentante in più classi: scegli quale chat aprire.')}</p>
      <ul class="elenco">
        {#each chats as c (c.group_id)}
          <li><a class="riga-chat" href="#/chat/{c.group_id}">
            <span class="voce"><strong>{c.name}</strong><span class="tenue">{c.members.map((m) => m.name).join(', ')}</span></span>
            {#if c.unread}<span class="pallino">{c.unread}</span>{/if}
          </a></li>
        {/each}
      </ul>
    {:else}
      <p class="lede">{rappresentante
        ? t('La chat compare quando nella tua classe ci sono almeno due rappresentanti.')
        : t('La chat è riservata ai rappresentanti di classe.')}</p>
    {/if}
  </div>
{:else if stato === 'assente'}
  <div class="schermata">
    <button type="button" class="torna" onclick={() => indietro('inbox')}><Icona nome="sinistra" size={20} />{t('Indietro')}</button>
    <h1 class="titolo">{t('Chat non disponibile')}</h1>
    <p class="lede">{t('La vedono solo i rappresentanti della classe, e solo quando sono almeno due.')}</p>
  </div>
{:else}
  <div class="chat">
    <header>
      <button type="button" class="tondo solo-telefono" data-indietro aria-label={t('Indietro')} onclick={() => indietro('inbox')}><Icona nome="sinistra" size={20} /></button>
      <div class="intestazione">
        <h1>{t('Chat rappresentanti')}{#if nome}<span class="classe">{` · ${nome}`}</span>{/if}</h1>
        <p class="dato tenue">{membri.map((m) => (m.id === io ? t('tu') : m.name)).join(' · ')}</p>
      </div>
    </header>

    <div class="flusso" role="log" aria-label={t('Messaggi')}>
      {#if stato === 'carica'}
        <p class="dato" role="status">{t('Caricamento…')}</p>
      {:else}
        {#if altri}
          <button type="button" class="pulsante tratteggiato prima" disabled={caricaPrima || !app.online} onclick={primaAncora}>{t('Messaggi precedenti')}</button>
        {:else if messaggi.length}
          <p class="inizio">{t('Qui inizia la chat. La leggono solo i rappresentanti della classe.')}</p>
        {/if}
        {#each giorni as g (g.chiave)}
          <h2 class="dato occhiello giorno"><span>{giornoRelativo(g.at, orologio.adesso)}</span></h2>
          {#each g.voci as { m, primo, ultimo: fine } (m.id)}
            {#if m.id === nuovoDa}<p class="nuovi" role="separator"><span>{t('Nuovi messaggi')}</span></p>{/if}
            <div class="messaggio" class:mio={m.mine} class:primo class:fine id="m-{m.id}">
              {#if !m.mine}
                <span class="volto">{#if primo}<Avatar nome={m.author.name} persona={m.author.id} size={30} />{/if}</span>
              {/if}
              <div class="corpo">
                {#if primo && !m.mine}<span class="autore">{m.author.name}</span>{/if}
                <button type="button" class="nuvola" class:in-partenza={m.id < 0} disabled={!m.mine || m.id < 0}
                  aria-expanded={m.mine && m.id > 0 ? scelto === m.id : undefined} onclick={() => tocca(m)}>
                  {#each pezzi(m.text, m.mentions) as p, n (n)}{#if p.chi}<mark class:a-me={p.chi === io}>{p.testo}</mark>{:else}{p.testo}{/if}{/each}
                </button>
                {#if scelto === m.id}
                  <button type="button" class="collegamento togli" disabled={!app.online} onclick={() => elimina(m)}>{conferma ? t('Tocca ancora per eliminare') : t('Elimina messaggio')}</button>
                {:else if m.id < 0}
                  <span class="ora">{t('Invio…')}</span>
                {:else if fine}
                  <span class="ora" title={quantoFa(m.at, orologio.adesso)}>{ora(m.at)}</span>
                {/if}
              </div>
            </div>
          {/each}
        {:else}
          <div class="vuota">
            <Icona nome="chat" size={34} spessore={1.2} />
            <p>{t('Ancora nessun messaggio. Scrivi agli altri rappresentanti: con @ menzioni qualcuno, e gli arriva una notifica.')}</p>
          </div>
        {/each}
        {#if scrivono.length}
          <div class="messaggio primo fine scrive" role="status">
            <span class="volto"><Avatar nome={scrivono[0]!.name} persona={scrivono[0]!.id} size={30} /></span>
            <div class="corpo">
              <span class="autore">{scrivono.length === 1 ? t('{nome} sta scrivendo', { nome: scrivono[0]!.name })
                : t('{nomi} stanno scrivendo', { nomi: scrivono.map((p) => p.name).join(', ') })}</span>
              <span class="nuvola puntini" aria-hidden="true"><i></i><i></i><i></i></span>
            </div>
          </div>
        {/if}
      {/if}
    </div>

    <form class="scrivi" onsubmit={invia}>
      {#if arrivati}
        <button type="button" class="arrivati" onclick={() => fondo(true)}><Icona nome="giu" size={16} />{arrivati === 1 ? t('1 messaggio nuovo') : t('{n} messaggi nuovi', { n: arrivati })}</button>
      {/if}
      {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
      {#if proposti.length}
        <div class="proposti" role="group" aria-label={t('Persone da menzionare')}>
          {#each proposti as p (p.id)}<button type="button" class="scelta" onclick={() => scegli(p)}>@{p.name}</button>{/each}
        </div>
      {/if}
      <div class="riga">
        <button type="button" class="tondo chiocciola" aria-label={t('Menziona qualcuno')} title={t('Menziona qualcuno')} onclick={chiocciola} disabled={stato !== 'pronta'}>@</button>
        <textarea bind:this={area} bind:value={testo} rows="1" maxlength={MAX} aria-label={t('Messaggio')} placeholder={t('Scrivi un messaggio')}
          oninput={scrivendo} onkeyup={segui} onclick={segui} onkeydown={tasto} disabled={stato !== 'pronta'}></textarea>
        <button type="submit" class="tondo manda" aria-label={t('Invia')} title={t('Invia')} disabled={!testo.trim() || !app.online || stato !== 'pronta'}><Icona nome="invia" size={20} spessore={1.7} /></button>
      </div>
    </form>
  </div>
{/if}

<style>
  .riga-chat { display: flex; align-items: center; justify-content: space-between; gap: 12px; width: 100%; min-height: 60px; }
  .riga-chat .voce strong { font-weight: 600; }

  .chat { width: 100%; max-width: 760px; min-height: 100dvh; margin: 0 auto; display: flex; flex-direction: column; }
  header {
    position: sticky; top: 0; z-index: 5; display: flex; align-items: center; gap: 6px;
    padding: var(--alto) var(--margine) 12px; background: var(--sfondo); border-bottom: 1px solid var(--filetto);
  }
  header .tondo { margin-left: -12px; }
  .intestazione { min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  h1 { font-family: var(--font-titoli); font-weight: 400; font-size: var(--t-3xl); line-height: 1; }
  .classe { color: var(--attenuato); }
  .intestazione p { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }

  .flusso { flex: 1; display: flex; flex-direction: column; gap: 3px; padding: 16px var(--margine) 12px; }
  .prima { align-self: center; margin-bottom: 8px; min-height: 40px; }
  .inizio { align-self: center; max-width: 34ch; margin: 4px 0 8px; text-align: center; font-size: var(--t-s); color: var(--attenuato); text-wrap: pretty; }
  .giorno { margin: 14px 0 8px; }
  .nuovi { display: flex; align-items: center; gap: 8px; margin: 10px 0 6px; color: var(--accento); font-family: var(--font-dati); font-size: var(--t-xs); letter-spacing: .08em; text-transform: uppercase; }
  .nuovi::before, .nuovi::after { content: ''; flex: 1; height: 1px; background: var(--accento); }

  .messaggio { display: flex; align-items: flex-start; gap: 8px; max-width: 100%; }
  .messaggio.primo { margin-top: 8px; }
  .volto { flex: none; width: 30px; }
  .corpo { display: flex; flex-direction: column; align-items: flex-start; gap: 3px; min-width: 0; max-width: min(78%, 520px); }
  .mio { justify-content: flex-end; }
  .mio .corpo { align-items: flex-end; }
  .autore { padding-left: 4px; font-size: var(--t-s); font-weight: 600; color: var(--inchiostro-2); }
  .nuvola {
    display: block; max-width: 100%; padding: 9px 13px; text-align: left; font-size: var(--t-b); line-height: 1.4;
    white-space: pre-wrap; overflow-wrap: anywhere; color: var(--inchiostro); cursor: default;
    background: var(--superficie); border: 1px solid var(--filetto); border-radius: 18px 18px 18px 6px;
  }
  .messaggio:not(.primo) .nuvola { border-top-left-radius: 6px; }
  .messaggio:not(.fine) .nuvola { border-bottom-left-radius: 6px; }
  .mio .nuvola { background: var(--inchiostro); border-color: var(--inchiostro); color: var(--sfondo); border-radius: 18px 18px 6px 18px; cursor: pointer; }
  .mio:not(.primo) .nuvola { border-top-right-radius: 6px; border-top-left-radius: 18px; }
  .mio:not(.fine) .nuvola { border-bottom-right-radius: 6px; border-bottom-left-radius: 18px; }
  .nuvola:disabled { opacity: 1; }
  .nuvola.in-partenza { opacity: .6; }
  mark { background: none; color: var(--accento); font-weight: 600; }
  mark.a-me { background: var(--accento); color: var(--su-accento); border-radius: 4px; padding: 0 3px; }
  .mio mark { color: inherit; text-decoration: underline; text-underline-offset: 3px; }
  .ora { padding: 0 6px 4px; font-family: var(--font-dati); font-size: var(--t-xs); color: var(--attenuato); }
  /* Tre puntini che salgono e scendono uno dopo l'altro, come nelle app di messaggi. */
  .puntini { display: inline-flex; align-items: center; gap: 4px; height: 38px; padding: 0 14px; }
  .puntini i { width: 7px; height: 7px; border-radius: 50%; background: var(--attenuato); }
  @media (prefers-reduced-motion: no-preference) {
    .scrive { animation: compare .2s ease-out; }
    .puntini i { animation: saltella 1.2s ease-in-out infinite; }
    .puntini i:nth-child(2) { animation-delay: .15s; }
    .puntini i:nth-child(3) { animation-delay: .3s; }
  }
  @keyframes saltella { 0%, 60%, 100% { translate: 0 0; opacity: .45; } 30% { translate: 0 -4px; opacity: 1; } }
  @keyframes compare { from { opacity: 0; translate: 0 6px; } }
  .togli { min-height: 32px; font-size: var(--t-s); padding: 0 4px; }
  .vuota { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 12px; padding: 48px 12px; text-align: center; color: var(--attenuato); }
  .vuota p { max-width: 36ch; font-size: var(--t-m); text-wrap: pretty; }

  .scrivi {
    position: sticky; bottom: 0; z-index: 5; display: flex; flex-direction: column; gap: 8px;
    padding: 10px var(--margine) calc(10px + var(--basso)); background: var(--sfondo); border-top: 1px solid var(--filetto);
  }
  .arrivati {
    position: absolute; top: -52px; left: 50%; translate: -50% 0; display: inline-flex; align-items: center; gap: 6px;
    min-height: 38px; padding: 0 14px; border-radius: 19px; background: var(--accento); color: var(--su-accento);
    font-size: var(--t-s); font-weight: 600; box-shadow: 0 4px 12px rgb(0 0 0 / .18); white-space: nowrap;
  }
  .proposti { display: flex; flex-wrap: wrap; gap: 6px; }
  .riga { display: flex; align-items: flex-end; gap: 6px; }
  textarea {
    flex: 1; min-height: 44px; max-height: 160px; resize: none; padding: 10px 14px; border-radius: 22px;
    font-size: var(--t-b); line-height: 1.35;
  }
  .chiocciola { border-radius: 50%; font-size: var(--t-l); color: var(--inchiostro-2); }
  .manda { border-radius: 50%; background: var(--inchiostro); color: var(--sfondo); }
  .manda:disabled { background: var(--filetto); color: var(--attenuato); }
  .errore { margin: 0; }

  @media (min-width: 900px) {
    .solo-telefono { display: none; }
    header { padding-top: 28px; }
    .scrivi { padding-bottom: 16px; }
  }
</style>
