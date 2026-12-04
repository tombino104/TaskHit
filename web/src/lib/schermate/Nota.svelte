<!-- Una nota: si legge, si scrive, si approva. #/nota/nuova~luogo, #/nota/p.id (privata) o #/nota/id (classe). -->
<script lang="ts">
  import { t } from '../i18n';
  import { onDestroy, onMount, untrack } from 'svelte';
  import EditorNota from '../ui/EditorNota.svelte';
  import EsploraNote from '../ui/EsploraNote.svelte';
  import Foglio from '../ui/Foglio.svelte';
  import Icona from '../ui/Icona.svelte';
  import Sblocco from '../ui/Sblocco.svelte';
  import { api } from '../api';
  import { app, avvisa, messaggio, sincronizza } from '../store.svelte';
  import { indietro, rotta, sostituisci } from '../router.svelte';
  import { colore } from '../events';
  import { dataBreve, daSecondi } from '../dates';
  import { aggiorna, carica, eliminaPersonale, note, nuovoId, salvaPersonale } from '../note/note.svelte';
  import { alberoCartelle, leggiLuogo, pulisciPercorso } from '../note/cartelle';
  import { nomeFile, pulito } from '../note/markdown';
  import { bozza, type Campi } from '../note/bozza';
  import { allegatiDi, nomiUnici, riferimenti } from '../note/allegati';
  import { adotta, aggiungi, apri, cifraDaParte, portaNellaClasse, scarta } from '../note/file';
  import { zip } from '../note/zip';

  // La pagina si ricrea quando cambia l'indirizzo: questi valgono per tutta la sua vita.
  const arg = rotta.arg;
  const nuova = arg === 'nuova' || arg.startsWith('nuova~');
  const idPersonale = arg.startsWith('p.') ? arg.slice(2) : null;
  const idClasse = !nuova && !idPersonale ? arg : null;
  const partenza = nuova ? leggiLuogo(arg.slice(6)) : null;

  const io = $derived(app.utente?.id ?? '');
  const materie = $derived(app.meta?.tags.filter((m) => !m.mia) ?? []);
  const gruppi = $derived([...(app.meta?.groups.filter((g) => g.mine && !g.work) ?? [])].sort((a, b) => Number(b.kind === 'classe') - Number(a.kind === 'classe')));
  const approva = $derived(app.utente?.role === 'rappresentante' || app.utente?.role === 'nerd');

  const classe = $derived(idClasse ? note.classe.find((n) => n.id === idClasse) : undefined);
  const personale = $derived(idPersonale ? note.personali.find((n) => n.id === idPersonale) : undefined);

  let cercata = $state(false);
  $effect(() => { void app.sbloccato; void carica(); });
  onMount(() => void aggiorna().finally(() => (cercata = true)));

  // --- Lettura ---
  let versione = $state<'attesa' | 'pubblicata'>('attesa');
  const inAttesa = $derived(classe?.draft && (versione === 'attesa' || !classe.published) ? classe.draft : null);
  const letta = $derived(personale ?? (classe ? (inAttesa ?? classe) : undefined));
  const materia = $derived(materie.find((m) => m.id === letta?.tag_id));
  const dove = $derived(classe ? [gruppi.find((g) => g.id === classe.group_id)?.name, note.cartelle.find((c) => c.id === (letta as { folder_id?: string | null } | undefined)?.folder_id)?.name].filter(Boolean).join(' · ') : personale?.folder ?? '');

  // Aprirla segna lette le sue notizie.
  let segnata = false;
  $effect(() => {
    if (segnata || !classe || !app.online) return;
    if (!app.inbox.items.some((i) => i.kind === 'note' && !i.read && i.payload.note?.id === classe.id && i.payload.action !== 'review')) return;
    segnata = true;
    untrack(() => void api.notaLetta(classe.id).then(sincronizza).catch(() => {}));
  });

  // --- Scrittura ---
  let modifica = $state(false);
  let campi = $state<Campi>({ titolo: '', corpo: '', dove: '', materia: '', cartella: '', percorso: '' });
  /** La revisione della nota della classe da cui si è partiti. */
  let rev = 0;
  let idNuovo = nuovoId();
  const nato = Math.floor(Date.now() / 1000);
  const privata = $derived(campi.dove === '');
  const cartelle = $derived(alberoCartelle(note.cartelle.filter((c) => c.group_id === campi.dove), campi.materia || null));
  const percorsi = $derived([...new Set(note.personali.map((n) => n.folder).filter(Boolean))].sort());
  const chiaveBozza = () => (modifica && !privata ? `${io}:${idClasse ?? 'nuova'}` : '');
  let toccata = false;
  let errore = $state('');

  function inizia() {
    errore = '';
    if (classe) {
      const c = classe.draft ?? classe;
      campi = { titolo: c.title, corpo: c.body, dove: classe.group_id, materia: c.tag_id ?? '', cartella: c.folder_id ?? '', percorso: '' };
      rev = classe.rev;
    } else if (personale) {
      campi = { titolo: personale.title, corpo: personale.body, dove: '', materia: personale.tag_id ?? '', cartella: '', percorso: personale.folder };
    }
    const ripresa = !idPersonale ? bozza.leggi(`${io}:${idClasse ?? 'nuova'}`) : null;
    if (ripresa && (idClasse || !partenza)) { campi = ripresa; avvisa(t('Ripresa la bozza che stavi scrivendo.')); }
    modifica = true; toccata = false;
  }

  const scritta = () => !!(campi.titolo.trim() || campi.corpo.trim());
  const comePersonale = (id: string) => ({
    id, title: campi.titolo.trim(), body: campi.corpo, tag_id: campi.materia || null, folder: pulisciPercorso(campi.percorso),
    created_at: personale?.created_at ?? nato, updated_at: Math.floor(Date.now() / 1000),
  });

  /** Gli allegati che la nota salvata ha già. */
  const gia = $derived(new Set(riferimenti([personale?.body, classe?.body, classe?.draft?.body].join('\n'))));
  const perLeggere = { apri: (id: string) => apri(io, id, !!personale) };
  const perScrivere = {
    apri: (id: string) => apri(io, id, privata),
    aggiungi: (f: File) => aggiungi(io, f, privata),
    adotta: (id: string) => adotta(io, id, privata, gia),
  };
  /** Una nota nuova si è già salvata tra le private mentre si scriveva. */
  let salvataPrivata = false;
  async function tieniPrivata(id: string) {
    await cifraDaParte(io, campi.corpo);
    await salvaPersonale(comePersonale(id));
    salvataPrivata = true;
  }

  // Le private si salvano da sole mentre si scrive; quelle della classe tengono una bozza sul dispositivo.
  let timer: ReturnType<typeof setTimeout> | undefined;
  function cambiata() {
    toccata = true;
    clearTimeout(timer);
    timer = setTimeout(() => void tieni(), 1200);
  }
  async function tieni() {
    clearTimeout(timer);
    if (!modifica || !toccata) return;
    toccata = false;
    if (privata) {
      if (app.sbloccato && scritta()) await tieniPrivata(idPersonale ?? idNuovo).catch((e) => (errore = messaggio(e)));
    } else bozza.scrivi(chiaveBozza(), $state.snapshot(campi));
  }
  const nascosta = () => { if (document.visibilityState === 'hidden') void tieni(); };
  onMount(() => { document.addEventListener('visibilitychange', nascosta); return () => document.removeEventListener('visibilitychange', nascosta); });
  onDestroy(() => void tieni());

  let occupato = $state(false);
  async function salva(ev: SubmitEvent) {
    ev.preventDefault();
    errore = '';
    if (!campi.titolo.trim()) { errore = t('Dai un titolo alla nota.'); return; }
    occupato = true;
    clearTimeout(timer);
    try {
      if (privata) {
        const id = idPersonale ?? idNuovo;
        await tieniPrivata(id);
        modifica = false;
        avvisa(app.online ? t('Salvato.') : t('Salvata sul dispositivo: partirà quando torna il server.'));
        if (nuova) sostituisci(`nota/p.${id}`);
      } else {
        // Prima i file: la nota non deve citare allegati che il gruppo non ha.
        campi.corpo = await portaNellaClasse(io, campi.corpo, campi.dove, gia);
        const contenuto = { title: campi.titolo.trim(), body: campi.corpo, tag_id: campi.materia || null, folder_id: campi.cartella || null };
        const chiave = chiaveBozza();
        let id = idClasse;
        let pubblicata: boolean;
        if (id) ({ published: pubblicata } = await api.salvaNota(id, { ...contenuto, rev }));
        else ({ id, published: pubblicata } = await api.creaNota({ ...contenuto, group_id: campi.dove }));
        modifica = false;
        bozza.togli(chiave);
        // Nata privata e poi destinata alla classe: la copia privata non serve più.
        if (nuova && salvataPrivata) await eliminaPersonale(idNuovo);
        await aggiorna();
        versione = 'attesa';
        avvisa(pubblicata ? t('Nota pubblicata.') : t('Mandata a chi la deve approvare.'));
        if (nuova) sostituisci(`nota/${id}`);
      }
    } catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }
  function lascia() {
    clearTimeout(timer);
    if (privata) { void tieni(); modifica = false; if (nuova) { if (scritta() && app.sbloccato) sostituisci(`nota/p.${idNuovo}`); else indietro('note'); } return; }
    bozza.togli(chiaveBozza());
    void scarta(io, riferimenti(campi.corpo).filter((id) => !gia.has(id)));
    modifica = false;
    if (nuova) indietro('note');
  }

  // --- Azioni ---
  let foglio = $state<'' | 'modifiche' | 'elimina' | 'condividi' | 'evento'>('');
  let commento = $state('');
  let gruppoScelto = $state('');
  let sblocco = $state(false);

  async function esegui(op: () => Promise<unknown>, fatto: string, dopo?: () => void) {
    errore = ''; occupato = true;
    try { await op(); await aggiorna(); foglio = ''; if (fatto) avvisa(fatto); dopo?.(); }
    catch (e) { errore = messaggio(e); if (!foglio) avvisa(errore); } finally { occupato = false; }
  }
  const approvala = () => void esegui(() => api.decidiNota(classe!.id, classe!.rev, true), t('Nota pubblicata.'), () => void sincronizza().catch(() => {}));
  function chiediModifiche(ev: SubmitEvent) {
    ev.preventDefault();
    void esegui(() => api.decidiNota(classe!.id, classe!.rev, false, commento), t('Richiesta inviata.'), () => void sincronizza().catch(() => {}));
  }
  function elimina() {
    if (idPersonale) void esegui(() => eliminaPersonale(idPersonale), t('Nota eliminata.'), () => indietro('note'));
    else void esegui(() => api.eliminaNota(idClasse!), t('Nota eliminata.'), () => indietro('note'));
  }
  function condividi(ev: SubmitEvent) {
    ev.preventDefault();
    const n = personale!;
    let id = '';
    void esegui(async () => {
      const body = await portaNellaClasse(io, n.body, gruppoScelto, new Set());
      ({ id } = await api.creaNota({ group_id: gruppoScelto, title: n.title || t('Senza titolo'), body, tag_id: n.tag_id, folder_id: null }));
      await eliminaPersonale(n.id);
    }, approva ? t('Nota pubblicata.') : t('Mandata a chi la deve approvare.'), () => sostituisci(`nota/${id}`));
  }

  // --- Eventi collegati ---
  const collegata = $derived(classe ? note.collegamenti.filter((l) => l.note_id === classe.id) : []);
  let cercaEvento = $state('');
  /** Gli eventi pubblici da ieri in poi, tolti quelli a cui è già collegata. */
  const eventi = $derived.by(() => {
    if (foglio !== 'evento') return [];
    const ieri = Date.now() / 1000 - 86_400;
    const presi = new Set(collegata.map((l) => l.event_id));
    const cerca = cercaEvento.trim().toLocaleLowerCase();
    return app.eventi.filter((e) => !e.privato && !e.attesa && e.starts_at >= ieri && !presi.has(e.id) && e.title.toLocaleLowerCase().includes(cerca)).slice(0, 40);
  });
  function collega(evento: string) {
    let attesa = false;
    void esegui(async () => { attesa = (await api.collegaAppunti(evento, { note_id: classe!.id })).pending; }, '', () => avvisa(attesa ? t('Richiesta mandata a chi la deve approvare.') : t('Appunti collegati.')));
  }

  function salvaFile(dati: Blob, nome: string) {
    const url = URL.createObjectURL(dati);
    Object.assign(document.createElement('a'), { href: url, download: nome }).click();
    setTimeout(() => URL.revokeObjectURL(url), 10_000);
  }
  /** La nota come file markdown; se ha allegati, uno zip con il testo e la loro cartella. */
  async function scarica() {
    const n = letta!;
    const allegati = allegatiDi(n.body);
    let testo = pulito(n.title, n.body);
    if (!allegati.length) return salvaFile(new Blob([testo], { type: 'text/markdown' }), nomeFile(n.title));
    occupato = true;
    const nomi = nomiUnici(allegati.map((a) => a.nome));
    const dentro: { nome: string; dati: Uint8Array }[] = [];
    let mancanti = 0;
    for (const [i, a] of allegati.entries()) {
      try {
        dentro.push({ nome: `allegati/${nomi[i]}`, dati: new Uint8Array(await perLeggere.apri(a.id)) });
        testo = testo.replaceAll(`](allegato:${a.id})`, `](allegati/${encodeURI(nomi[i]!)})`);
      } catch { mancanti++; }
    }
    occupato = false;
    const nome = nomeFile(n.title);
    salvaFile(new Blob(zip([{ nome, dati: new TextEncoder().encode(testo) }, ...dentro]) as BlobPart[], { type: 'application/zip' }), nome.replace(/\.md$/, '.zip'));
    if (mancanti) avvisa(t('{n} allegati non si sono potuti scaricare.', { n: mancanti }));
  }
  if (nuova) {
    const l = partenza;
    const cartella = l?.tipo === 'cartella' ? note.cartelle.find((c) => c.id === l.id) : undefined;
    const gruppo = untrack(() => cartella?.group_id ?? (l?.tipo === 'materia' ? (gruppi[0]?.id ?? '') : ''));
    campi = { titolo: '', corpo: '', dove: gruppo, materia: (cartella?.tag_id ?? (l?.tipo === 'materia' ? l.id : null)) ?? '', cartella: cartella?.id ?? '', percorso: l?.tipo === 'personale' ? l.percorso : '' };
    untrack(inizia);
  }
</script>

<div class="schermata dettaglio" data-non-ricaricare={modifica ? '' : undefined}>
  <aside><EsploraNote corrente={arg} /></aside>
  <div class="foglio">
  <button type="button" class="torna" onclick={() => indietro('note')}><Icona nome="sinistra" size={20} />{t('Note')}</button>

  {#if modifica}
    <form onsubmit={salva}>
      <input class="titolo-nota" bind:value={campi.titolo} oninput={cambiata} placeholder={t('Titolo della nota')} aria-label={t('Titolo della nota')} maxlength="120" />
      <div class="dove">
        <label class="campo"><span class="dato tenue">{t('Dove')}</span>
          <select bind:value={campi.dove} onchange={() => { campi.cartella = ''; cambiata(); }} disabled={!nuova}>
            <option value="">{t('Solo per me')}</option>
            {#each gruppi as g (g.id)}<option value={g.id}>{g.name}</option>{/each}
          </select></label>
        <label class="campo"><span class="dato tenue">{t('Materia')}</span>
          <select bind:value={campi.materia} onchange={() => { campi.cartella = ''; cambiata(); }}>
            <option value="">{t('Senza materia')}</option>
            {#each materie as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
          </select></label>
        {#if privata}
          <label class="campo intera"><span class="dato tenue">{t('Cartella (facoltativa, «/» per le sottocartelle)')}</span>
            <input bind:value={campi.percorso} oninput={cambiata} list="cartelle-mie" maxlength="120" autocomplete="off" /></label>
          <datalist id="cartelle-mie">{#each percorsi as p (p)}<option value={p}></option>{/each}</datalist>
        {:else if cartelle.length}
          <label class="campo intera"><span class="dato tenue">{t('Cartella')}</span>
            <select bind:value={campi.cartella} onchange={cambiata}>
              <option value="">{t('Nessuna')}</option>
              {#each cartelle as c (c.id)}<option value={c.id}>{'— '.repeat(c.livello)}{c.name}</option>{/each}
            </select></label>
        {/if}
      </div>

      <EditorNota valore={campi.corpo} modifica etichetta={t('Testo della nota')} allegati={perScrivere} onchange={(m) => { campi.corpo = m; cambiata(); }} />

      {#if privata && !app.sbloccato}
        <button type="button" class="pulsante" onclick={() => (sblocco = true)}><Icona nome="lucchetto" size={18} />{t('Sblocca le note private')}</button>
      {:else if privata}
        <p class="nota">{t('Cifrata sul dispositivo: nessun altro può leggerla. Si salva da sola mentre scrivi.')}</p>
      {:else if !approva}
        <p class="nota">{t('La classe la vedrà quando un rappresentante o un nerd l’avrà approvata.')}</p>
      {/if}
      {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
      <div class="azioni">
        <button type="submit" class="pulsante pieno grande" disabled={occupato || (privata ? !app.sbloccato : !app.online)}>
          {privata ? t('Fine') : approva ? t('Pubblica') : t('Manda in approvazione')}</button>
        <button type="button" class="pulsante grande" onclick={lascia}>{privata ? t('Chiudi') : t('Annulla modifiche')}</button>
      </div>
      {#if !privata && !app.online}<p class="nota">{t('Senza server la bozza resta sul dispositivo.')}</p>{/if}
    </form>
  {:else if letta}
    <article>
      <p class="dato testa">
        <span><i class="quadratino" style:background={colore(app.meta, letta.tag_id)}></i><span>{[materia?.name ?? t('Senza materia'), dove].filter(Boolean).join(' · ')}</span></span>
      </p>
      <h1 class="titolo">{letta.title || t('Senza titolo')}</h1>
      <p class="chi">
        {#if personale}
          <Icona nome="lucchetto" size={14} />{t('Privata')} · {dataBreve(daSecondi(personale.updated_at))}
          {#if personale.errore} · <strong>{personale.errore}</strong>{:else if personale.attesa} · {t('da inviare')}{/if}
        {:else if classe}
          {t('di {chi}', { chi: classe.author })} · {dataBreve(daSecondi(classe.updated_at))}
          {#if classe.updated_by && classe.updated_by !== classe.author} · {t('ritoccata da {chi}', { chi: classe.updated_by })}{/if}
        {/if}
      </p>

      {#if classe?.draft}
        <div class="riquadro">
          <strong>{classe.draft.status === 'changes' ? t('Modifiche richieste') : classe.published ? t('Modifica in attesa di approvazione') : t('In attesa di approvazione')}</strong>
          {#if classe.draft.status === 'changes' && classe.draft.comment}<p class="commento">{classe.draft.comment}</p>{/if}
          {#if classe.published}
            <div class="segmenti" role="radiogroup" aria-label={t('Versione mostrata')}>
              <button type="button" role="radio" aria-checked={versione === 'attesa'} onclick={() => (versione = 'attesa')}>{t('Quella nuova')}</button>
              <button type="button" role="radio" aria-checked={versione === 'pubblicata'} onclick={() => (versione = 'pubblicata')}>{t('Quella pubblicata')}</button>
            </div>
          {/if}
          {#if classe.can_review && classe.draft.status === 'pending'}
            <div class="azioni">
              <button type="button" class="pulsante pieno" disabled={occupato || !app.online} onclick={approvala}>{t('Approva e pubblica')}</button>
              <button type="button" class="pulsante" disabled={!app.online} onclick={() => { commento = ''; errore = ''; foglio = 'modifiche'; }}>{t('Chiedi modifiche')}</button>
            </div>
          {/if}
        </div>
      {/if}

      <EditorNota valore={letta.body} allegati={perLeggere} />

      {#if collegata.length}
        <section class="collegata">
          <h2 class="dato">{t('Collegata a')}</h2>
          {#each collegata as l (l.id)}
            <a href="#/evento/{l.event_id}"><Icona nome="calendario" size={18} /><span>{l.event_title} · {dataBreve(daSecondi(l.event_starts_at))}{l.pending ? ` · ${t('in attesa')}` : ''}</span></a>
          {/each}
        </section>
      {/if}
    </article>

    <div class="azioni">
      {#if personale || classe?.can_edit}
        <button type="button" class="pulsante pieno" disabled={!!classe && !app.online} onclick={inizia}><Icona nome="matita" size={18} />{t('Modifica')}</button>
      {/if}
      <button type="button" class="pulsante" disabled={occupato} onclick={() => void scarica()}>{letta && riferimenti(letta.body).length ? t('Scarica .zip') : t('Scarica .md')}</button>
      {#if classe?.published}
        <button type="button" class="pulsante" disabled={!app.online} onclick={() => { cercaEvento = ''; errore = ''; foglio = 'evento'; }}>{approva ? t('Collega a un evento') : t('Chiedi di collegarla a un evento')}</button>
      {/if}
      {#if personale && gruppi.length}
        <button type="button" class="pulsante" disabled={!app.online} onclick={() => { gruppoScelto = gruppi[0]!.id; errore = ''; foglio = 'condividi'; }}>{t('Condividi con la classe')}</button>
      {/if}
      {#if personale || classe?.can_delete}
        <button type="button" class="collegamento" disabled={!!classe && !app.online} onclick={() => { errore = ''; foglio = 'elimina'; }}>{t('Elimina')}</button>
      {/if}
    </div>
  {:else if idPersonale && !app.sbloccato}
    <button type="button" class="pulsante" onclick={() => (sblocco = true)}><Icona nome="lucchetto" size={18} />{t('Sblocca le note private')}</button>
  {:else if !note.pronte || (!cercata && app.online)}
    <p class="dato" role="status">{t('Caricamento…')}</p>
  {:else}
    <h1 class="titolo">{t('Nota non trovata')}</h1>
    <p class="lede">{t('È stata eliminata, oppure non puoi vederla.')}</p>
  {/if}
  </div>
</div>

<Sblocco riga={false} bind:aperto={sblocco} />

{#if foglio === 'modifiche'}
  <Foglio titolo={t('Chiedi modifiche')} onclose={() => (foglio = '')}>
    <form onsubmit={chiediModifiche}>
      <label class="campo"><span class="dato tenue">{t('Cosa va cambiato')}</span><textarea bind:value={commento} required maxlength="1000" rows="4"></textarea></label>
      {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
      <button type="submit" class="pulsante pieno grande" disabled={occupato}>{t('Invia la richiesta')}</button>
    </form>
  </Foglio>
{:else if foglio === 'elimina'}
  <Foglio titolo={t('Eliminare la nota?')} onclose={() => (foglio = '')}>
    <p class="lede">{idPersonale ? t('La nota sparisce da tutti i tuoi dispositivi. Non si può recuperare.') : t('La nota sparisce per tutta la classe. Non si può recuperare.')}</p>
    {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
    <button type="button" class="pulsante pieno grande" disabled={occupato} onclick={elimina}>{t('Elimina la nota')}</button>
  </Foglio>
{:else if foglio === 'evento'}
  <Foglio titolo={approva ? t('Collega a un evento') : t('Chiedi di collegarla a un evento')} onclose={() => (foglio = '')}>
    <input type="search" class="cerca" bind:value={cercaEvento} placeholder={t('Cerca un evento')} aria-label={t('Cerca un evento')} />
    {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
    <ul class="eventi">
      {#each eventi as e (e.id)}
        <li><button type="button" disabled={occupato} onclick={() => collega(e.id)}>
          <i class="quadratino" style:background={colore(app.meta, e.tag_id)}></i>
          <span class="voce"><span>{e.title}</span><span class="dato tenue">{dataBreve(daSecondi(e.starts_at))}</span></span>
        </button></li>
      {:else}
        <li class="chi">{t('Nessun evento in arrivo.')}</li>
      {/each}
    </ul>
  </Foglio>
{:else if foglio === 'condividi'}
  <Foglio titolo={t('Condividi con la classe')} onclose={() => (foglio = '')}>
    <form onsubmit={condividi}>
      <p class="lede">{approva ? t('Diventa una nota della classe, leggibile da tutto il gruppo, e non è più privata.') : t('Diventa una nota della classe e non è più privata: la vedranno tutti dopo l’approvazione.')}</p>
      <label class="campo"><span class="dato tenue">{t('Gruppo')}</span><select bind:value={gruppoScelto}>{#each gruppi as g (g.id)}<option value={g.id}>{g.name}</option>{/each}</select></label>
      {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
      <button type="submit" class="pulsante pieno grande" disabled={occupato}>{t('Condividi')}</button>
    </form>
  </Foglio>
{/if}

<style>
  .torna { margin-bottom: -8px; }
  form, article { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .titolo-nota { width: 100%; border: 0; border-radius: 0; background: transparent; padding: 0; font-family: var(--font-titoli); font-size: var(--t-4xl); line-height: 1.1; color: var(--inchiostro); }
  .dove { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
  .intera { grid-column: 1 / -1; }
  .azioni { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .testa > span { display: flex; align-items: center; gap: 6px; }
  .titolo { overflow-wrap: anywhere; border-bottom: 1px solid var(--inchiostro); padding-bottom: 12px; }
  .chi { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; font-size: var(--t-s); color: var(--attenuato); }
  .riquadro { gap: 8px; }
  .commento { white-space: pre-wrap; overflow-wrap: anywhere; }
  textarea { width: 100%; border: 1px solid var(--inchiostro); border-radius: 0; background: transparent; padding: 8px; font: inherit; font-size: var(--t-l); resize: vertical; }
  .foglio { display: flex; flex-direction: column; gap: 16px; min-width: 0; }
  .collegata { display: flex; flex-direction: column; border-top: 1px solid var(--inchiostro); padding-top: 8px; }
  .collegata a { display: flex; align-items: center; gap: 8px; min-height: 40px; border-bottom: 1px solid var(--filetto); overflow-wrap: anywhere; }
  .cerca { width: 100%; min-height: 44px; border: 0; border-bottom: 1px solid var(--inchiostro); border-radius: 0; background: transparent; font-size: var(--t-l); }
  .eventi { display: flex; flex-direction: column; max-height: 46dvh; overflow-y: auto; }
  .eventi li { display: flex; border-bottom: 1px solid var(--filetto); }
  .eventi button { display: flex; flex: 1; align-items: center; gap: 10px; min-height: 52px; text-align: left; }
  aside { display: none; }
  @media (min-width: 900px) { .schermata.dettaglio { max-width: 760px; } }
  /* Sugli schermi larghi le cartelle restano a sinistra anche mentre si legge o si scrive. */
  @media (min-width: 1100px) {
    .schermata.dettaglio { max-width: 1120px; display: grid; grid-template-columns: 230px minmax(0, 1fr); gap: 36px; align-items: start; }
    aside { display: block; position: sticky; top: 20px; max-height: calc(100dvh - 40px); overflow-y: auto; }
    .foglio { max-width: 780px; }
  }
</style>
