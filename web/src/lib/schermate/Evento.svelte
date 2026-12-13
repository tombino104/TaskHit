<script lang="ts">
  import { frecce } from '../frecce';
  import { invioAdAppChiusa } from '../coda';
  import { t } from '../i18n';
  import Avatar from '../ui/Avatar.svelte';
  import Foglio from '../ui/Foglio.svelte';
  import Icona from '../ui/Icona.svelte';
  import Sblocco from '../ui/Sblocco.svelte';
  import Turni from '../ui/Turni.svelte';
  import { api, type VoceStoria } from '../api';
  import { apribili, sito } from '../link';
  import { applica, elenco, MAX_APPUNTI, righe, type Stile } from '../appunti';
  import { app, avvisa, salvaAppunti, eliminaEvento, eventoVisto, messaggio, pubblicaOra, ritentaInvio, sincronizza } from '../store.svelte';
  import { indietro, rotta, scambia, vai } from '../router.svelte';
  import { scorrimento, versoFreccia } from '../scorrimento';
  import { scivola, sfuma } from '../anima';
  import { untrack } from 'svelte';
  import {
    accanto, etichettaGruppo, fraseStoria, gruppoDi, interoGiorno, periodo, quandoOrario, materiaDi, NOMI_RUOLO, seguenti, statoEvento, testoAvvisi, testoSu, tipoDi,
  } from '../events';
  import { dirittoSu } from '../lavori';
  import { daSecondi, dataLunga, maiuscola, meseBreve, momento, nomeGiorno, ora } from '../dates';
  import { notifiche } from '../notifiche.svelte';
  import { tingiCima } from '../theme';

  const evento = $derived(app.eventi.find((e) => e.id === rotta.arg));
  const materia = $derived(evento ? materiaDi(app.meta, evento.tag_id) : undefined);
  const tinta = $derived(materia?.color ?? '#B4B3BA');
  const inizio = $derived(evento ? daSecondi(evento.starts_at) : new Date());
  const intero = $derived(!!evento && interoGiorno(evento));
  const giorni = $derived(evento ? periodo(evento) : '');
  const gruppo = $derived(gruppoDi(app.meta, evento?.group_id ?? null));
  const alunno = $derived(gruppo?.members.find((m) => m.id === evento?.subject_id)?.name);
  // Un evento non ancora partito è solo di questo dispositivo: si corregge e si elimina liberamente.
  const diritto = $derived(!evento || !app.utente ? 'no' : evento.privato || evento.attesa ? 'diretto' : dirittoSu(app.utente, gruppo));
  /** Chi decide sulle proposte di questo evento. */
  const approva = $derived(gruppo?.work ? t('il capogruppo') : t('un rappresentante'));
  const modificato = $derived(!!evento && evento.rev > 1);

  // Da una notifica si può arrivare prima che l'evento sia stato scaricato: si rilegge dal server prima di dire che non c'è.
  let cercato = $state('');
  const cercando = $derived(!evento && app.online && cercato !== rotta.arg);
  $effect(() => {
    if (!cercando) return;
    const id = rotta.arg;
    untrack(() => void sincronizza().catch(() => { /* resta quello che c'è */ }).finally(() => (cercato = id)));
  });

  // Guardare l'evento vale come aver letto le sue notifiche, anche se arrivano mentre è aperto.
  $effect(() => { if (evento && !evento.attesa) void eventoVisto(evento); });

  // Sul telefono, barra di stato e bordo in alto prendono il colore dell'evento finché la pagina è aperta.
  $effect(() => { if (evento) return tingiCima(tinta); });

  // Appunti personali: li vede e li scrive solo chi è dentro il proprio account.
  let scrivendo = $state(false);
  let bozza = $state('');
  let salvando = $state(false);
  let erroreAppunti = $state('');
  let campo = $state<HTMLTextAreaElement | undefined>();
  const appunti = $derived(evento ? (app.appunti[evento.id] ?? '') : '');
  // Cambiando evento si chiude l'editor.
  $effect(() => { void evento?.id; scrivendo = false; erroreAppunti = ''; });
  function apriAppunti() { bozza = appunti; erroreAppunti = ''; scrivendo = true; }
  async function chiudiAppunti() {
    if (!evento) return;
    salvando = true; erroreAppunti = '';
    try { await salvaAppunti(evento.id, bozza); scrivendo = false; }
    catch (e) { erroreAppunti = messaggio(e); }
    finally { salvando = false; }
  }
  function formatta(stile: Exclude<Stile, ''> | 'elenco') {
    if (!campo) return;
    const r = stile === 'elenco' ? elenco(bozza, campo.selectionStart, campo.selectionEnd) : applica(bozza, campo.selectionStart, campo.selectionEnd, stile);
    bozza = r.testo;
    const c = campo;
    queueMicrotask(() => { c.focus(); c.setSelectionRange(r.da, r.a); });
  }

  let storia = $state<VoceStoria[]>([]);
  // Si ricarica quando cambia l'evento o la sua revisione.
  $effect(() => {
    const id = evento?.attesa ? undefined : evento?.id, privato = evento?.privato;
    void evento?.rev;
    storia = [];
    if (!id || privato) return;
    let valida = true;
    api.storia(id).then((r) => { if (valida) storia = r.history; }).catch(() => { /* offline */ });
    return () => { valida = false; };
  });
  /** Per i privati il server non ha cronologia: bastano creazione e ultima modifica. */
  const cronologia = $derived.by(() => {
    if (!evento || evento.attesa) return [];
    if (!evento.privato) return storia.map((v) => ({ at: v.at, testo: fraseStoria(app.meta, v) }));
    const voci = [{ at: evento.created_at, testo: t('Hai creato l\'evento.') }];
    if (modificato) voci.unshift({ at: evento.updated_at, testo: t('Hai modificato l\'evento.') });
    return voci;
  });

  let foglio = $state<'' | 'azioni' | 'elimina' | 'avvisi'>('');
  let nota = $state('');
  let errore = $state('');
  let occupato = $state(false);

  /** Pubblica subito, oppure ritenta l'invio. */
  async function esegui(azione: () => Promise<void>, fatto?: string) {
    errore = ''; occupato = true;
    try { await azione(); if (fatto) avvisa(fatto); }
    catch (e) { avvisa(messaggio(e)); }
    finally { occupato = false; }
  }

  // Si passa all'evento prima o dopo con le frecce (schermo largo), la tastiera, il dito o il trackpad.
  const vicini = $derived(accanto(app.eventi, app.filtri, rotta.arg));
  let pagina = $state<HTMLElement>();
  function passa(verso: -1 | 1) {
    const altro = verso > 0 ? vicini.dopo : vicini.prima;
    if (!altro || foglio) return;
    nota = ''; errore = '';
    scambia(`evento/${altro.id}`);
    if (!pagina) return;
    sfuma([pagina]);
    // Si muove solo il contenuto: la testata colorata resta ferma da bordo a bordo.
    scivola(pagina.querySelectorAll('.interno, .corpo'), verso);
  }
  function tasto(e: KeyboardEvent) {
    const verso = versoFreccia(e);
    if (verso) passa(verso);
  }

  // Le date successive di un evento ricorrente: eliminando si sceglie se toglierle insieme.
  const dopo = $derived(evento ? seguenti(app.eventi, evento) : []);
  const scegliQuante = $derived(dopo.length > 0 && diritto === 'diretto' && !evento?.publish_at);
  let quante = $state<'una' | 'seguenti'>('una');
  $effect(() => { if (foglio !== 'elimina') quante = 'una'; });

  async function elimina() {
    if (!evento) return;
    errore = ''; occupato = true;
    try {
      const insieme = scegliQuante && quante === 'seguenti' ? [...dopo] : [];
      const esito = await eliminaEvento(evento, nota.trim() || undefined, insieme);
      foglio = '';
      avvisa(esito === 'proposed' ? t('Proposta di eliminazione inviata.') : insieme.length ? t('{n} date eliminate.', { n: insieme.length + 1 }) : t('Evento eliminato.'));
      indietro('oggi');
    } catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }
</script>

<svelte:window onkeydown={tasto} />

{#if cercando}
  <div class="schermata"><p class="dato" role="status">{t('Caricamento…')}</p></div>
{:else if !evento}
  <div class="schermata">
    <button type="button" class="torna" onclick={() => indietro()}><Icona nome="sinistra" size={20} />{t('Indietro')}</button>
    <h1 class="titolo">{t('Evento non disponibile')}</h1>
    <p class="lede">{t('Forse è stato eliminato, oppure è un evento privato ancora bloccato.')}</p>
    <Sblocco />
  </div>
{:else}
  <!-- La zona dell'orologio resta del colore dell'evento, anche scorrendo. -->
  <div class="cima" style:background={tinta} aria-hidden="true"></div>
  <article class="dettaglio" bind:this={pagina} use:scorrimento={passa}>
    <header style:background={tinta} style:color={testoSu(tinta)}>
      <div class="interno">
        <div class="comandi">
          <button type="button" class="cerchio" data-indietro aria-label={t('Indietro')} onclick={() => indietro()}><Icona nome="sinistra" size={20} spessore={1.6} /></button>
          <button type="button" class="cerchio" aria-label={t('Altre azioni')} onclick={() => (foglio = 'azioni')}><Icona nome="altro" size={20} /></button>
        </div>
        <div class="quando">
          <div class="giorno">
            <span class="mono">{nomeGiorno(inizio).toUpperCase()}</span>
            <span class="numero">{inizio.getDate()}</span>
          </div>
          <div class="mono ore">
            <span>{meseBreve(inizio).toUpperCase()} {inizio.getFullYear()}</span>
            {#if intero}
              <span class="ora">{giorni || t('Tutto il giorno')}</span>
            {:else}
              <span class="ora">{ora(evento.starts_at)}</span>
              {#if evento.ends_at}<span class="ora">{ora(evento.ends_at)}</span>{/if}
            {/if}
          </div>
        </div>
      </div>
    </header>

    <div class="corpo">
      <div class="etichette">
        <span class="dato tipo">{[t(tipoDi(app.meta, evento.label_id)?.name ?? 'Evento'), evento.sub_kind && t(evento.sub_kind)].filter(Boolean).join(' · ')}</span>
        {#if materia}<span class="dato materia"><i class="quadratino" style:background={materia.color}></i>{materia.name}</span>{/if}
      </div>

      <h1>{evento.title}</h1>

      {#if evento.attesa}
        <div class="stato" class:rifiutato={evento.attesa.errore !== null} role="status">
          <strong><Icona nome="carica" size={16} />{statoEvento(evento)}</strong>
          <span>{evento.attesa.errore ?? (invioAdAppChiusa()
            ? t('È solo su questo dispositivo: partirà da solo appena il server risponde.')
            : t('È solo su questo dispositivo: partirà quando riapri l’app e il server risponde.'))}</span>
          {#if evento.attesa.errore !== null}
            <button type="button" class="pulsante" disabled={occupato || !app.online} onclick={() => esegui(() => ritentaInvio(evento!))}>{t('Riprova')}</button>
          {/if}
        </div>
      {:else if evento.publish_at}
        <div class="stato programmato" role="status">
          <strong><Icona nome="orologio" size={16} />{statoEvento(evento)}</strong>
          <span>{t('Fino ad allora lo vedono solo i rappresentanti.')}</span>
          {#if diritto === 'diretto'}
            <button type="button" class="pulsante" disabled={occupato || !app.online} onclick={() => esegui(() => pubblicaOra(evento!), t('Evento pubblicato.'))}>{t('Pubblica ora')}</button>
          {/if}
        </div>
      {/if}

      {#if evento.proposed}
        <p class="errore">{t('Hai proposto una modifica: aspetta che decida {chi}.', { chi: approva })}</p>
      {/if}

      {#if evento.turns}{#key evento.id}<Turni {evento} />{/key}{/if}

      <div class="autore">
        <Avatar nome={evento.created_by.name} persona={evento.created_by.id} size={34} />
        <div>
          <span><strong>{evento.created_by.name}</strong> · {NOMI_RUOLO[evento.created_by.role]} · {t('creato il {data}', { data: momento(evento.created_at).split(',')[0] })}</span>
          {#if modificato}
            <span class="tenue">{t('Modificato da {nome} ({ruolo}) il {quando}', { nome: evento.updated_by.name, ruolo: NOMI_RUOLO[evento.updated_by.role], quando: momento(evento.updated_at) })}{evento.approved_by ? t(' · approvato') : ''}</span>
          {/if}
        </div>
      </div>

      <dl class="scheda-dati">
        <dt>{t('Quando')}</dt>
        <dd>
          {#if giorni && evento.ends_at}{t('Da {da} a {a}', { da: dataLunga(inizio), a: dataLunga(daSecondi(evento.ends_at)) })}
          {:else}{dataLunga(inizio)}, {quandoOrario(evento)}{/if}
        </dd>
        {#if evento.serie}
          <dt>{t('Ripetizione')}</dt>
          <dd>{dopo.length ? t('Evento ricorrente: {n} date dopo questa', { n: dopo.length }) : t('Evento ricorrente: questa è l’ultima data')}</dd>
        {/if}
        <dt>{t('Per')}</dt>
        <dd>{evento.privato ? t('Solo tu') : alunno ? `${alunno} · ${etichettaGruppo(gruppo)}` : etichettaGruppo(gruppo)}</dd>
        <dt>{t('Visibilità')}</dt>
        <dd>
          <Icona nome={evento.privato ? 'lucchetto' : 'globo'} size={16} />
          {evento.privato ? t('Privato, lo vedi solo tu') : gruppo?.kind === 'gruppo' ? t('Pubblico, lo vede tutto il gruppo') : t('Pubblico, lo vede tutta la classe')}
        </dd>
        <dt>{t('Avviso')}</dt>
        <dd>{testoAvvisi(evento.alerts)}</dd>
      </dl>

      {#if evento.description}
        <section class="argomento">
          <h2 class="dato">{t('Argomento')}</h2>
          <p>{evento.description}</p>
        </section>
      {/if}

      {#if app.sbloccato}
        <section class="appunti">
          <h2 class="dato">{t('Appunti')}</h2>
          {#if scrivendo}
            <div class="formati" role="toolbar" aria-label={t('Formato')}>
              <button type="button" aria-label={t('Grassetto')} onclick={() => formatta('b')}><b>B</b></button>
              <button type="button" aria-label={t('Corsivo')} onclick={() => formatta('i')}><i>I</i></button>
              <button type="button" aria-label={t('Sottolineato')} onclick={() => formatta('u')}><u>S</u></button>
              <button type="button" aria-label={t('Barrato')} onclick={() => formatta('s')}><s>B</s></button>
              <button type="button" aria-label={t('Elenco puntato')} onclick={() => formatta('elenco')}>•</button>
            </div>
            <textarea bind:this={campo} bind:value={bozza} maxlength={MAX_APPUNTI} rows="5" placeholder={t('Solo per te: nessun altro li vede.')} aria-label={t('Appunti')}></textarea>
            {#if erroreAppunti}<p class="errore" role="alert">{erroreAppunti}</p>{/if}
            <div class="azioni">
              <button type="button" class="pulsante" disabled={salvando} onclick={() => (scrivendo = false)}>{t('Annulla')}</button>
              <button type="button" class="pulsante pieno" disabled={salvando || (!app.online)} aria-busy={salvando} onclick={chiudiAppunti}>{t('Salva')}</button>
            </div>
          {:else if appunti}
            <div class="testo">
              {#each righe(appunti) as r, i (i)}
                <p class:punto={r.punto}>{#each r.pezzi as z, j (j)}{#if z.stile === 'b'}<strong>{z.testo}</strong>{:else if z.stile === 'i'}<em>{z.testo}</em>{:else if z.stile === 'u'}<u>{z.testo}</u>{:else if z.stile === 's'}<s>{z.testo}</s>{:else}{z.testo}{/if}{/each}</p>
              {/each}
            </div>
            <button type="button" class="pulsante" onclick={apriAppunti}>{t('Modifica appunti')}</button>
          {:else}
            <button type="button" class="pulsante" onclick={apriAppunti}>{t('Aggiungi appunti')}</button>
          {/if}
        </section>
      {/if}

      {#if apribili(evento.links).length}
        <section class="risorse">
          <h2 class="dato">{t('Link')}</h2>
          <ul>
            {#each apribili(evento.links) as l, i (i)}
              <li>
                <a href={l.url} target="_blank" rel="noopener noreferrer">
                  <Icona nome="collega" size={18} />
                  <span><strong>{l.name ?? sito(l.url)}</strong><small>{l.name ? sito(l.url) : l.url}</small></span>
                </a>
              </li>
            {/each}
          </ul>
        </section>
      {/if}

      {#if cronologia.length}
        <!-- Chiusa all'inizio, anche passando da un evento all'altro. -->
        {#key evento.id}
          <details class="cronologia">
            <summary><h2 class="dato">{t('Cronologia')} · {cronologia.length}</h2><Icona nome="destra" size={16} /></summary>
            <ol>
              {#each cronologia as v, i (i)}
                <li>
                  <i aria-hidden="true" class:ultima={i === 0}></i>
                  <span class="mono tenue">{momento(v.at).replace(',', ' ·').toUpperCase()}</span>
                  <span>{v.testo}</span>
                </li>
              {/each}
            </ol>
          </details>
        {/key}
      {/if}
    </div>
  </article>

  {#if vicini.prima}
    <button type="button" class="freccia prima" aria-label={t('Evento precedente')} title="{t('Evento precedente')}: {vicini.prima.title}" onclick={() => passa(-1)}><Icona nome="sinistra" size={30} spessore={1.4} /></button>
  {/if}
  {#if vicini.dopo}
    <button type="button" class="freccia dopo" aria-label={t('Evento successivo')} title="{t('Evento successivo')}: {vicini.dopo.title}" onclick={() => passa(1)}><Icona nome="destra" size={30} spessore={1.4} /></button>
  {/if}

  {#if diritto !== 'no'}
    <div role="toolbar" aria-label={t('Azioni evento')} class="strumenti">
      <a href="#/modifica/{evento.id}" class="modifica"><Icona nome="matita" size={18} spessore={1.6} />{diritto === 'proposta' ? t('Proponi modifica') : t('Modifica')}</a>
      <span aria-hidden="true"></span>
      <button type="button" aria-label={t('Promemoria')} onclick={() => (foglio = 'avvisi')}><Icona nome="campana" size={19} spessore={1.6} /></button>
      <span aria-hidden="true"></span>
      <button type="button" aria-label={diritto === 'proposta' ? t('Proponi di eliminare l\'evento') : t('Elimina evento')} onclick={() => (foglio = 'elimina')}><Icona nome="cestino" size={19} spessore={1.6} /></button>
    </div>
  {/if}

  {#if foglio === 'azioni'}
    <Foglio titolo={t('Azioni')} onclose={() => (foglio = '')}>
      <button type="button" class="pulsante grande" onclick={() => vai(`nuovo/copia-${evento.id}`)}>{t('Duplica evento')}</button>
      {#if diritto !== 'no'}
        <button type="button" class="pulsante grande" onclick={() => (foglio = 'elimina')}>{diritto === 'proposta' ? t('Proponi di eliminarlo') : t('Elimina evento')}</button>
      {/if}
    </Foglio>
  {:else if foglio === 'avvisi'}
    <Foglio titolo={t('Promemoria')} onclose={() => (foglio = '')}>
      <p class="lede">{t('Avvisi scelti:')} <strong>{testoAvvisi(evento.alerts)}</strong>.</p>
      <p class="nota">{notifiche.attive ? t('Gli avvisi arrivano come notifica su questo dispositivo.') : t('Per ricevere gli avvisi attiva le notifiche su questo dispositivo.')}</p>
      {#if !notifiche.attive}<a href="#/notifiche" class="pulsante grande">{t('Vai alle notifiche')}</a>{/if}
      <a href="#/modifica/{evento.id}" class="pulsante pieno grande">{t('Cambia avvisi')}</a>
    </Foglio>
  {:else if foglio === 'elimina'}
    <Foglio titolo={diritto === 'proposta' ? t('Proponi di eliminare') : t('Eliminare?')} onclose={() => { foglio = ''; errore = ''; }}>
      <p class="lede">«{evento.title}», {dataLunga(inizio).toLowerCase()}.
        {evento.attesa ? t('Non è ancora stato inviato: sparisce da questo dispositivo.')
          : evento.publish_at ? t('Non è ancora pubblicato: nessuno riceve notifiche.')
          : diritto === 'proposta' ? t('L’evento resta finché {chi} approva.', { chi: approva }) : evento.privato ? t('Il contenuto cifrato viene cancellato e non si può recuperare.') : t('Chi fa parte del gruppo riceve una notifica. Non si può annullare.')}</p>
      {#if diritto === 'proposta'}
        <label class="campo"><span class="dato">{t('Nota per chi approva · facoltativa')}</span><input bind:value={nota} maxlength="300" placeholder={maiuscola(t('perché va eliminato?'))} /></label>
      {/if}
      {#if scegliQuante}
        <div role="radiogroup" {@attach frecce} aria-label={t('Evento ricorrente')} class="segmenti quante">
          <button type="button" role="radio" aria-checked={quante === 'una'} onclick={() => (quante = 'una')}>{t('Solo questa data')}</button>
          <button type="button" role="radio" aria-checked={quante === 'seguenti'} onclick={() => (quante = 'seguenti')}>{t('Anche le successive ({n})', { n: dopo.length })}</button>
        </div>
      {/if}
      {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
      <button type="button" class="pulsante pieno grande" disabled={occupato || (!app.online && !evento.attesa)} aria-busy={occupato} onclick={elimina}>
        {diritto === 'proposta' ? t('Invia per approvazione') : t('Elimina evento')}
      </button>
    </Foglio>
  {/if}
{/if}

<style>
  :global(.quante > *) { min-height: 44px; font-size: var(--t-m); }
  .dettaglio { overflow-x: clip; line-height: 1.5; min-height: 100dvh; padding-bottom: calc(120px + var(--basso)); touch-action: pan-y pinch-zoom; }
  .freccia { display: none; }
  header { min-height: 318px; display: flex; }
  .cima { position: fixed; z-index: 9; top: 0; left: 0; right: 0; height: env(safe-area-inset-top); }
  @media (min-width: 900px) { .cima { display: none; } }
  .interno { width: 100%; max-width: 620px; margin: 0 auto; padding: var(--alto) 16px 20px 24px; display: flex; flex-direction: column; justify-content: space-between; gap: 24px; }
  .comandi { display: flex; justify-content: space-between; margin-left: -8px; }
  .cerchio { width: 44px; height: 44px; border: 1px solid currentColor; border-radius: 50%; display: flex; align-items: center; justify-content: center; }
  header :focus-visible { outline-color: currentColor; }
  .quando { display: flex; align-items: flex-end; justify-content: space-between; gap: 12px; }
  .giorno { display: flex; flex-direction: column; }
  .giorno .mono { font-size: var(--t-s); letter-spacing: .1em; }
  .numero { font-family: var(--font-titoli); font-size: clamp(140px, 45vw, 176px); line-height: .78; letter-spacing: -.03em; }
  .ore { display: flex; flex-direction: column; align-items: flex-end; gap: 2px; font-size: var(--t-s); letter-spacing: .06em; padding: 0 8px 4px 0; }
  .ora { font-size: var(--t-xl); letter-spacing: 0; }
  .corpo { max-width: 620px; margin: 0 auto; padding: 22px 24px 0; display: flex; flex-direction: column; gap: 16px; }
  .etichette { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .tipo { min-height: 26px; padding: 0 10px; border: 1px solid var(--inchiostro); display: inline-flex; align-items: center; color: var(--inchiostro); }
  .materia { display: inline-flex; align-items: center; gap: 6px; }
  .materia .quadratino { width: 9px; height: 9px; }
  h1 { font-size: clamp(40px, 13vw, 50px); line-height: .98; letter-spacing: -.01em; text-wrap: balance; overflow-wrap: anywhere; }
  .stato { display: flex; flex-direction: column; align-items: flex-start; gap: 6px; padding: 12px 14px; font-size: var(--t-m); border: 1.5px dotted var(--attenuato); }
  .stato.programmato { border: 1.5px dashed var(--inchiostro-2); }
  .stato.rifiutato { border-color: var(--accento); }
  .stato strong { display: flex; align-items: center; gap: 6px; font-weight: 600; }
  .stato .pulsante { margin-top: 4px; }
  .autore { display: flex; gap: 12px; align-items: flex-start; padding-bottom: 16px; border-bottom: 1px solid var(--filetto); }
  .autore div { display: flex; flex-direction: column; gap: 2px; font-size: var(--t-s); color: var(--inchiostro-2); }
  .autore strong { color: var(--inchiostro); font-weight: 600; }
  .scheda-dati { grid-template-columns: 96px minmax(0, 1fr); }
  .argomento { display: flex; flex-direction: column; gap: 8px; padding-top: 4px; }
  .argomento p { font-size: var(--t-l); line-height: 1.6; text-wrap: pretty; white-space: pre-line; overflow-wrap: anywhere; display: flow-root; }
  /* Capolettera rialzato: la prima riga poggia sulla stessa base della lettera grande. */
  .argomento p::first-letter { font-family: var(--font-titoli); font-size: var(--t-6xl); line-height: 1; padding-right: 1px; color: var(--accento); }
  .appunti { display: flex; flex-direction: column; align-items: flex-start; gap: 8px; }
  .appunti textarea { width: 100%; font: inherit; font-size: var(--t-m); line-height: 1.5; padding: 10px 12px; border: 1px solid var(--inchiostro); background: transparent; color: inherit; resize: vertical; }
  .appunti .testo { width: 100%; font-size: var(--t-m); line-height: 1.55; overflow-wrap: anywhere; padding: 10px 12px; border-left: 2px solid var(--accento); }
  .appunti .testo p { margin: 0; min-height: 1.55em; white-space: pre-wrap; }
  .appunti .testo p.punto { padding-left: 1.2em; position: relative; }
  .appunti .testo p.punto::before { content: '•'; position: absolute; left: .3em; }
  .formati { display: flex; gap: 4px; }
  .formati button { min-width: 44px; height: 44px; border: 1px solid var(--inchiostro); display: inline-flex; align-items: center; justify-content: center; }
  .azioni { display: flex; gap: 8px; }
  .risorse { display: flex; flex-direction: column; gap: 4px; }
  .risorse ul { list-style: none; margin: 0; padding: 0; }
  /* Non sono voci della cronologia: niente rientro né linea. */
  .risorse li { padding: 0; font-size: var(--t-m); }
  .risorse a { display: flex; align-items: center; gap: 12px; min-height: 52px; padding: 8px 0; border-bottom: 1px solid var(--filetto); }
  .risorse a :global(svg) { flex: none; }
  .risorse span { min-width: 0; display: flex; flex-direction: column; }
  .risorse strong { font-weight: 600; overflow-wrap: anywhere; }
  .risorse small { font-size: var(--t-s); color: var(--attenuato); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  summary { display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 44px; border-bottom: 1px solid var(--filetto); cursor: pointer; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  .cronologia[open] summary { margin-bottom: 8px; }
  .cronologia[open] summary :global(svg) { transform: rotate(90deg); }
  ol { margin-left: 4px; border-left: 1px solid var(--inchiostro); }
  li { position: relative; display: flex; flex-direction: column; gap: 2px; padding: 6px 0 10px 16px; font-size: var(--t-m); }
  li .mono { font-size: var(--t-xs); }
  li i { position: absolute; left: -5px; top: 11px; width: 9px; height: 9px; border-radius: 50%; background: var(--sfondo); border: 1px solid var(--inchiostro); }
  li i.ultima { background: var(--accento); border-color: var(--accento); }
  .strumenti { position: fixed; z-index: 10; left: 50%; bottom: calc(24px + var(--basso)); transform: translateX(-50%); display: flex; align-items: center; background: var(--inchiostro); color: var(--sfondo); border-radius: 30px; padding: 4px; box-shadow: 0 10px 30px rgba(0, 0, 0, .18); white-space: nowrap; }
  .strumenti a, .strumenti button { color: var(--sfondo); height: 48px; display: flex; align-items: center; justify-content: center; border-radius: 24px; }
  .modifica { padding: 0 18px; gap: 8px; font-size: var(--t-m); font-weight: 500; }
  .strumenti button { width: 52px; }
  .strumenti span { width: 1px; height: 22px; background: rgba(127, 127, 127, .45); }
  @media (min-width: 900px) { header .interno { padding-top: 28px; } .strumenti { left: calc(50% + var(--barra) / 2); } }
  /* Le frecce stanno a metà dello spazio ai lati del testo; sul telefono (anche coricato) si usa il dito. */
  @media (min-width: 900px) and (min-height: 500px) {
    .interno, .corpo { max-width: min(620px, calc(100% - 144px)); }
    .freccia { --spazio: max(72px, (100vw - var(--barra) - 620px) / 2); position: fixed; z-index: 8; top: 62%; display: flex; align-items: center; justify-content: center; width: 56px; height: 56px; border: 1.5px solid var(--inchiostro); border-radius: 50%; background: var(--sfondo); color: var(--inchiostro); }
    .freccia.prima { left: calc(var(--barra) + var(--spazio) / 2 - 28px); }
    .freccia.dopo { right: calc(var(--spazio) / 2 - 28px); }
  }
</style>
