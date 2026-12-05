<script lang="ts">
  import { frecce } from '../frecce';
  import { invioAdAppChiusa } from '../coda';
  import { t } from '../i18n';
  import { untrack } from 'svelte';
  import Foglio from '../ui/Foglio.svelte';
  import Interruttore from '../ui/Interruttore.svelte';
  import Icona from '../ui/Icona.svelte';
  import { ridotte } from '../anima';
  import Sblocco from '../ui/Sblocco.svelte';
  import CampoData from '../ui/CampoData.svelte';
  import CampoOrario from '../ui/CampoOrario.svelte';
  import RigaCampo from '../ui/RigaCampo.svelte';
  import { api, type Link } from '../api';
  import { MASSIMO_LINK, indirizzo, sito } from '../link';
  import { app, avvisa, creaSerie, messaggio, salvaEvento, salvaSezione, sincronizza } from '../store.svelte';
  import { indietro, rotta, sostituisci } from '../router.svelte';
  import { AVVISI, MASSIMO_GIORNI, commuta, eProva, etichettaGruppo, giorniDi, impegniDel, interoGiorno, nomeModo, periodo, puoPubblicare, seguenti } from '../events';
  import { dirittoSu } from '../lavori';
  import { GIORNI, aSecondi, chiave, chiaveDi, chiaveValida, daChiave, dataBreve, indiceGiorno, maiuscola, ora, piuGiorni } from '../dates';
  import { MASSIMO_DATE, dateRicorrenti, distanza } from '../serie';

  // Il componente viene ricreato a ogni indirizzo (vedi App.svelte): i valori iniziali si leggono una volta.
  const { modo, arg } = untrack(() => ({ modo: rotta.nome, arg: rotta.arg }));
  const origine = untrack(() => app.eventi.find((e) => e.id === (modo === 'modifica' ? arg : arg.replace(/^copia-/, ''))));
  const esistente = modo === 'modifica' ? (origine ?? null) : null;
  const ruolo = untrack(() => app.utente!.role);
  /** Il ruolo nella classe: decide materie, tipi nuovi e quali tipi valgono per gli eventi privati. */
  const rappresentante = ruolo === 'rappresentante';
  const alunno = puoPubblicare(ruolo) === 'no';
  const gruppi = $derived(app.meta?.groups ?? []);
  // Dove si può pubblicare o proporre. Un evento esistente non entra né esce dai gruppi di lavoro.
  const gruppiMiei = untrack(() => {
    const io = app.utente!;
    const possibili = app.meta?.groups.filter((g) => g.mine && dirittoSu(io, g) !== 'no') ?? [];
    const attuale = app.meta?.groups.find((g) => g.id === origine?.group_id);
    if (!esistente || esistente.attesa || !attuale) return possibili;
    return possibili.filter((g) => (attuale.work ? g.id === attuale.id : !g.work));
  });
  const predefinito = untrack(() => app.meta?.labels.find((t) => !t.hidden && (!alunno || t.personal)));
  // Un evento vecchio (anche privato) può avere un tipo o una modalità ritirati: si portano a quelli di oggi.
  const iniziale = untrack(() => {
    const t = app.meta?.labels.find((x) => x.id === origine?.label_id);
    if (!origine) return null;
    if (t?.hidden) {
      const v = app.meta?.labels.find((x) => !x.hidden && x.subs.includes('recupero'));
      return { tipo: v?.id ?? null, sotto: v?.subs.includes('recupero') ? 'recupero' : null };
    }
    const sotto = origine.sub_kind === 'teorica' && t?.subs.includes('scritta') ? 'scritta' : origine.sub_kind;
    // Un evento privato può citare un tipo eliminato: resta senza.
    return t ? { tipo: origine.label_id, sotto } : { tipo: null, sotto: null };
  });

  let titolo = $state(origine?.title ?? '');
  let tipo = $state<string | null>(iniziale?.tipo ?? predefinito?.id ?? null);
  let sotto = $state<string | null>(iniziale ? iniziale.sotto : (predefinito?.subs[0] ?? null));
  let materia = $state<string | null>(untrack(() => app.meta?.tags.find((x) => x.id === origine?.tag_id)?.id ?? null));
  let giorno = $state(origine ? chiaveDi(origine.starts_at) : chiaveValida(arg) ? arg : chiave(new Date()));
  const eraIntero = !!origine && interoGiorno(origine);
  const eraLungo = !!origine && giorniDi(origine).length > 1;
  let durata = $state<'uno' | 'piu'>(eraLungo ? 'piu' : 'uno');
  let ultimo = $state(eraLungo ? chiaveDi(origine!.ends_at!) : '');
  let dalle = $state(origine && !eraIntero ? ora(origine.starts_at) : '08:00');
  let alle = $state(origine?.ends_at && !eraIntero ? ora(origine.ends_at) : '');
  let per = $state<'classe' | 'alunno'>(origine?.subject_id ? 'alunno' : 'classe');
  let gruppo = $state(origine?.group_id ?? (gruppiMiei.find((g) => g.kind === 'classe') ?? gruppiMiei[0])?.id ?? '');
  let soggetto = $state(origine?.subject_id ?? '');
  let privato = $state(origine ? origine.privato : alunno || !gruppiMiei.length);
  let avvisi = $state([...(origine?.alerts ?? [])]);
  let descrizione = $state(origine?.description ?? '');
  /** Una riga per link, come si sta scrivendo; ce n'è sempre almeno una da riempire. */
  let link = $state((origine?.links?.length ? origine.links : [{ url: '', name: null }]).map((l) => ({ url: l.url, name: l.name ?? '' })));
  const scritti = $derived(link.filter((l) => l.url.trim() || l.name.trim()));
  const testoRigaLink = $derived(scritti.map((l) => l.name.trim() || sito(indirizzo(l.url) ?? l.url.trim())).join(', ') || t('Aggiungi'));
  const togliLink = (i: number) => { link = link.length > 1 ? link.filter((_, n) => n !== i) : [{ url: '', name: '' }]; };
  let nota = $state('');
  let errore = $state('');
  let occupato = $state(false);
  let sblocco = $state(false);

  // Pubblicazione programmata: di partenza è quella dell'evento, altrimenti domani mattina.
  const uscita = esistente?.publish_at ?? null;
  let esce = $state<'subito' | 'poi'>(uscita ? 'poi' : 'subito');
  let giornoUscita = $state(uscita ? chiaveDi(uscita) : chiave(piuGiorni(new Date(), 1)));
  let oraUscita = $state(uscita ? ora(uscita) : '08:00');
  /** Si possono creare anche senza server gli eventi nuovi e quelli che non sono ancora partiti. */
  const rimandabile = !esistente || !!esistente.attesa;

  const scelto = $derived(app.meta?.labels.find((t) => t.id === tipo));
  /** Senza orari: più giorni, oppure vacanze e stage. */
  const intero = $derived(durata === 'piu' || !!scelto?.days_off);
  const tardi = $derived(!!giorno && !!giornoUscita && !!oraUscita && aSecondi(giornoUscita, oraUscita) > aSecondi(giorno, intero ? '00:00' : dalle || '00:00'));
  /** Cosa c'è già nel giorno scelto, per non mettere una verifica nel posto sbagliato. */
  const giaPreso = $derived(scelto?.days_off || !giorno ? null
    : impegniDel(app.eventi, app.meta, giorno, privato ? null : (gruppi.find((g) => g.id === gruppo) ?? null), esistente?.id));
  const membri = $derived(gruppi.find((g) => g.id === gruppo)?.members ?? []);
  const destinazione = $derived(gruppi.find((g) => g.id === gruppo));
  const diritto = $derived(app.utente ? dirittoSu(app.utente, destinazione) : 'no');
  const proposta = $derived(!privato && diritto === 'proposta');
  // Gli alunni hanno meno tipi per gli eventi privati: tornando privato si sceglie un tipo ammesso.
  $effect(() => {
    if (privato && alunno && untrack(() => app.meta?.labels.find((t) => t.id === tipo))?.personal === false) untrack(() => scegliTipo(predefinito?.id ?? ''));
  });
  // Ricorrenza: solo per un evento nuovo di un giorno che esce senza approvazione.
  let ripete = $state<'no' | 'si'>('no');
  let giorniScelti = $state<number[]>([]);
  let fineSerie = $state('');
  const ripetibile = $derived(!esistente && durata === 'uno' && !proposta);
  const ricorrente = $derived(ripetibile && ripete === 'si');
  const date = $derived(ricorrente ? dateRicorrenti(giorno, fineSerie, giorniScelti) : []);
  function scegliRipete(v: 'no' | 'si') {
    ripete = v;
    if (v === 'no' || !giorno) return;
    if (!giorniScelti.length) giorniScelti = [indiceGiorno(daChiave(giorno))];
    if (fineSerie <= giorno) fineSerie = chiave(piuGiorni(daChiave(giorno), 28));
  }
  // Modificando una data di una serie si può portare il cambiamento anche sulle successive.
  const dopo = $derived(esistente && !esistente.publish_at && durata === 'uno' && !proposta ? seguenti(app.eventi, esistente) : []);
  let applica = $state<'una' | 'seguenti'>('una');
  /** Solo i rappresentanti, per gli eventi pubblici della classe non ancora pubblicati. */
  const programmabile = $derived(!ricorrente && !privato && rappresentante && !!destinazione && !destinazione.work && (rimandabile || !!esistente?.publish_at));
  const programmato = $derived(programmabile && esce === 'poi');
  const testi = $derived(
    programmato ? { nota: t('Fino ad allora lo vedono solo i rappresentanti. La notifica parte alla pubblicazione.'), cta: t('Programma pubblicazione') }
    : privato ? { nota: alunno ? t('Come alunno puoi aggiungere interrogazioni ed eventi personali. Restano privati.') : t('Evento privato: lo vedi solo tu, anche offline.'), cta: t('Salva evento') }
    : proposta ? { nota: t(esistente ? 'La modifica sarà applicata quando {chi} approva.' : 'L’evento sarà pubblicato quando {chi} approva.', { chi: destinazione?.work ? t('il capogruppo') : t('un rappresentante') }), cta: t('Invia per approvazione') }
    : { nota: t('L’evento sarà visibile subito al gruppo e comparirà nell’Inbox di tutti.'), cta: !esistente ? t('Pubblica evento') : programmabile && uscita ? t('Pubblica ora') : t('Salva modifiche') },
  );
  const vietato = modo === 'modifica' && (!esistente || (!esistente.privato && !esistente.attesa && untrack(() => dirittoSu(app.utente!, app.meta?.groups.find((g) => g.id === esistente.group_id))) === 'no'));

  // La scheda mostra aperti titolo, tipo e materia; il resto sta su righe che dicono già il valore.
  let aperte = $state({ quando: false, ripete: false, per: false, visibilita: false, avvisi: false, descrizione: false, link: false, uscita: false });
  const giornoScritto = (k: string) => (k ? dataBreve(daChiave(k)) : t('Scegli'));
  const nomeCorto = (i: number) => maiuscola(GIORNI[i]!.slice(0, 3));
  const testoRipete = $derived(ripete === 'no' ? t('No')
    : `${[...giorniScelti].sort().map(nomeCorto).join(', ') || t('Scegli')} · ${t('fino al {data}', { data: giornoScritto(fineSerie).toLowerCase() })}`);
  const testoQuando = $derived(durata === 'piu' ? `${giornoScritto(giorno)} → ${giornoScritto(ultimo)}`
    : intero || !dalle ? giornoScritto(giorno) : `${giornoScritto(giorno)}, ${dalle}${alle ? `–${alle}` : ''}`);
  const testoPer = $derived.by(() => {
    if (privato) return `${app.utente?.display_name ?? ''}${t(' (tu)')}`;
    const g = destinazione ? etichettaGruppo(destinazione) : '';
    return per === 'alunno' ? `${membri.find((m) => m.id === soggetto)?.name ?? t('Scegli l\'alunno')} · ${g}` : g;
  });
  const testoAvvisi = $derived(AVVISI.filter((a) => avvisi.includes(a.id)).map((a) => a.nome).join(', ') || t('Nessuno'));
  const testoUscita = $derived(esce === 'poi' ? `${giornoScritto(giornoUscita)}, ${oraUscita}` : t('Subito'));

  /** Quanti impegni dello stesso giorno si elencano subito. */
  const PROVE_IN_VISTA = 2;
  const cosaCe = (e: { title: string; tag_id: string | null }) => [e.title, app.meta?.tags.find((m) => m.id === e.tag_id)?.name].filter(Boolean).join(' · ');

  let campoTitolo = $state<HTMLInputElement>();
  const senzaTitolo = $derived(!!errore && !titolo.trim());

  /** L'errore si mostra in fondo; la riga che lo riguarda si apre da sola. */
  function ferma(testo: string, riga?: keyof typeof aperte) {
    errore = testo;
    if (riga) aperte[riga] = true;
  }

  function scegliDurata(d: 'uno' | 'piu') {
    durata = d;
    if (d === 'piu' && giorno && ultimo <= giorno) ultimo = chiave(piuGiorni(daChiave(giorno), 1));
  }

  function scegliTipo(id: string) {
    tipo = id;
    sotto = app.meta?.labels.find((t) => t.id === id)?.subs[0] ?? null;
  }

  async function salva(ev: SubmitEvent) {
    ev.preventDefault(); errore = '';
    if (!titolo.trim()) {
      // Il campo sta in cima, spesso fuori vista: ci si torna sopra con il cursore.
      campoTitolo?.focus({ preventScroll: true });
      campoTitolo?.scrollIntoView({ block: 'center', behavior: ridotte() ? 'auto' : 'smooth' });
      return ferma(t('Scrivi un titolo.'));
    }
    if (!giorno || (!intero && !dalle) || (durata === 'piu' && !ultimo)) return ferma(intero ? t('Scegli le date.') : t('Scegli data e ora.'), 'quando');
    if (durata === 'piu' && ultimo <= giorno) return ferma(t('L\'ultimo giorno deve venire dopo il primo.'), 'quando');
    const inizio = aSecondi(giorno, intero ? '00:00' : dalle);
    const fine = intero ? aSecondi(durata === 'piu' ? ultimo : giorno, '23:59') : alle ? aSecondi(giorno, alle) : null;
    if (fine !== null && fine <= inizio) return ferma(t('L\'ora di fine deve seguire quella di inizio.'), 'quando');
    if (fine !== null && giorniDi({ starts_at: inizio, ends_at: fine }).length > MASSIMO_GIORNI) return ferma(t('Un evento può durare al massimo {n} giorni.', { n: MASSIMO_GIORNI }), 'quando');
    if (privato && !app.sbloccato) { sblocco = true; return; }
    if (!privato && per === 'alunno' && !membri.some((m) => m.id === soggetto)) return ferma(t('Scegli a quale alunno si riferisce.'), 'per');
    let publish_at: number | undefined;
    if (programmato) {
      if (!giornoUscita || !oraUscita) return ferma(t('Scegli quando pubblicarlo.'), 'uscita');
      publish_at = aSecondi(giornoUscita, oraUscita);
      if (publish_at !== uscita && publish_at * 1000 <= Date.now()) return ferma(t('Scegli un momento futuro per la pubblicazione.'), 'uscita');
    } else if (programmabile && uscita) publish_at = 0;
    if (ricorrente) {
      if (!giorniScelti.length) return ferma(t('Scegli in quali giorni si ripete.'), 'ripete');
      if (!date.length) return ferma(t('Fino a quella data non cade nessuno dei giorni scelti.'), 'ripete');
      if (date.length > MASSIMO_DATE) return ferma(t('Un evento ricorrente ha al massimo {n} date: anticipa la fine.', { n: MASSIMO_DATE }), 'ripete');
    }
    const elenco = date, serie = ricorrente;
    const links: Link[] = [];
    for (const l of scritti) {
      const url = indirizzo(l.url);
      if (!url) return ferma(l.url.trim() ? t('«{testo}» non è un indirizzo valido.', { testo: l.url.trim() }) : t('A un link manca l’indirizzo.'), 'link');
      links.push({ url, name: l.name.trim() || null });
    }
    occupato = true;
    try {
      const campi = { title: titolo.trim(), description: descrizione.trim() || null, tag_id: materia, label_id: tipo, sub_kind: sotto, starts_at: inizio, ends_at: fine, alerts: $state.snapshot(avvisi), links };
      const destinatari = privato ? { privato: true as const } : { privato: false as const, group_id: gruppo, subject_id: per === 'alunno' ? soggetto : null, nota: proposta ? nota.trim() || undefined : undefined, publish_at };
      /** Gli stessi orari in un altro giorno. */
      const nelGiorno = (k: string) => ({ starts_at: aSecondi(k, intero ? '00:00' : dalle), ends_at: intero ? aSecondi(k, '23:59') : alle ? aSecondi(k, alle) : null });
      // Se data e orari non cambiano, ogni data successiva tiene i suoi.
      const spostato = !!esistente && (inizio !== esistente.starts_at || fine !== esistente.ends_at);
      const salto = esistente ? distanza(chiaveDi(esistente.starts_at), giorno) : 0;
      const successive = applica === 'seguenti' ? dopo.map((e) => ({
        evento: e,
        ...(spostato ? nelGiorno(chiave(piuGiorni(daChiave(chiaveDi(e.starts_at)), salto))) : { starts_at: e.starts_at, ends_at: e.ends_at }),
      })) : [];
      const esito = serie ? await creaSerie(elenco.map(nelGiorno), campi, destinatari) : await salvaEvento(esistente, campi, destinatari, successive);
      avvisa(serie && esito !== 'queued' ? t('{n} date aggiunte.', { n: elenco.length }) : esito === 'queued' ? (invioAdAppChiusa() ? t('Salvato sul dispositivo: partirà quando torna il server.') : t('Salvato sul dispositivo: riapri l’app quando torna il server.')) : esito === 'scheduled' ? t('Pubblicazione programmata.')
        : esito === 'proposed' ? t('Proposta inviata.') : esito === 'published' ? t('Evento pubblicato.') : t('Evento salvato.'));
      if (modo === 'modifica') indietro('oggi'); else sostituisci(`calendario/${serie ? elenco[0] : giorno}`);
    } catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }

  // --- Nuovo tipo ---
  let nuovoTipo = $state(false);
  let nomeTipo = $state('');
  let erroreTipo = $state('');
  let tipoNelGrafico = $state(true);
  async function creaTipo(ev: SubmitEvent) {
    ev.preventDefault(); erroreTipo = '';
    try {
      const { id } = await api.creaTipo(nomeTipo, false, tipoNelGrafico);
      await sincronizza();
      scegliTipo(id); nomeTipo = ''; nuovoTipo = false;
    } catch (e) { erroreTipo = messaggio(e); }
  }

  // --- Nuova materia ---
  let nuovaMateria = $state(false);
  let nomeMateria = $state('');
  let coloreMateria = $state('#2A9D8F');
  let erroreMateria = $state('');
  /** Una sezione personale vale solo per gli eventi privati; il rappresentante sceglie, gli altri creano solo quelle. */
  let soloMia = $state(true);
  const personale = $derived(privato && (!rappresentante || soloMia));
  function apriMateria() {
    if (privato && !rappresentante && !app.sbloccato) { sblocco = true; return; }
    soloMia = true; erroreMateria = ''; nuovaMateria = true;
  }
  // Passando a pubblico una sezione personale non si può tenere.
  $effect(() => { if (!privato && app.meta?.tags.find((x) => x.id === materia)?.mia) materia = null; });
  async function creaMateria(ev: SubmitEvent) {
    ev.preventDefault(); erroreMateria = '';
    if (personale && !app.sbloccato) { sblocco = true; return; }
    try {
      const id = personale ? await salvaSezione({ name: nomeMateria, color: coloreMateria }) : (await api.creaMateria(nomeMateria, coloreMateria)).id;
      await sincronizza();
      materia = id; nomeMateria = ''; nuovaMateria = false;
    } catch (e) { erroreMateria = messaggio(e); }
  }
</script>

<div class="pagina" data-non-ricaricare>
  <header>
    <span class="dato">{modo === 'modifica' ? t('Modifica evento') : t('Nuovo evento')}</span>
    <button type="button" class="tondo" aria-label={t('Chiudi')} onclick={() => indietro()}><Icona nome="chiudi" /></button>
  </header>

  {#if vietato}
    <div class="schermata"><p class="lede">{t('Questo evento non è disponibile per la modifica.')}</p><Sblocco /></div>
  {:else}
    <form onsubmit={salva} novalidate>
      <label class="campo">
        <span class="dato">{t('Titolo')}</span>
        <input class="titolo-evento" bind:this={campoTitolo} bind:value={titolo} aria-invalid={senzaTitolo || undefined} aria-describedby={senzaTitolo ? 'errore-evento' : undefined} maxlength="120" placeholder={t('Di cosa si tratta?')} />
      </label>

      <fieldset>
        <legend class="nascosto">{t('Tipo · etichetta')}</legend>
        <div role="radiogroup" {@attach frecce} aria-label={t('Tipo')} class="scelte">
          {#each app.meta?.labels.filter((x) => !x.hidden) ?? [] as x (x.id)}
            <button type="button" role="radio" class="scelta tipo" aria-checked={tipo === x.id} disabled={privato && alunno && !x.personal} onclick={() => scegliTipo(x.id)}>{t(x.name)}</button>
          {/each}
          {#if rappresentante}
            <button type="button" class="scelta nuova" onclick={() => (nuovoTipo = true)}>{t('+ Nuovo tipo')}</button>
          {/if}
        </div>
        {#if scelto?.subs.length}
          <div role="radiogroup" {@attach frecce} aria-label={t('Modalità')} class="modi">
            {#each scelto.subs as s (s)}
              <button type="button" role="radio" aria-checked={sotto === s} onclick={() => (sotto = s)}><span aria-hidden="true"><i></i></span>{nomeModo(s)}</button>
            {/each}
          </div>
        {/if}
      </fieldset>

      <fieldset>
        <legend class="nascosto">{t('Materia')}</legend>
        <div role="radiogroup" {@attach frecce} aria-label={t('Materia')} class="scelte">
          {#each app.meta?.tags.filter((x) => privato || !x.mia) ?? [] as m (m.id)}
            <button type="button" role="radio" class="scelta materia" aria-checked={materia === m.id} onclick={() => (materia = materia === m.id ? null : m.id)}>
              <i class="quadratino grande" style:background={m.color}></i>{m.name}
              {#if m.mia}<span class="mia" title={t('Solo tua')}><Icona nome="lucchetto" size={12} /></span>{/if}
            </button>
          {/each}
          {#if rappresentante || privato}
            <button type="button" class="scelta nuova" onclick={apriMateria}>{rappresentante ? t('+ Nuova materia') : t('+ Sezione mia')}</button>
          {/if}
        </div>
      </fieldset>

      <div class="righe">
        <RigaCampo nome={t('Quando')} valore={testoQuando} bind:aperta={aperte.quando}>
        <div role="radiogroup" {@attach frecce} aria-label={t('Durata')} class="segmenti durata">
          <button type="button" role="radio" aria-checked={durata === 'uno'} onclick={() => scegliDurata('uno')}>{t('Un giorno')}</button>
          <button type="button" role="radio" aria-checked={durata === 'piu'} onclick={() => scegliDurata('piu')}>{t('Più giorni')}</button>
        </div>
        <div class="quando" class:intero class:date={durata === 'piu'}>
          <CampoData etichetta={durata === 'piu' ? t('Primo giorno') : t('Data')} tipo="date" bind:valore={giorno} testo={giorno ? dataBreve(daChiave(giorno)) : t('Scegli')} />
          {#if durata === 'piu'}
            <CampoData etichetta={t('Ultimo giorno')} tipo="date" bind:valore={ultimo} testo={ultimo ? dataBreve(daChiave(ultimo)) : t('Scegli')} />
          {:else if !intero}
            <CampoOrario etichetta={t('Dalle')} bind:valore={dalle} />
            <CampoOrario etichetta={t('Alle')} bind:valore={alle} facoltativo />
          {/if}
        </div>
        </RigaCampo>
        {#if ripetibile}
          <RigaCampo nome={t('Ripeti')} valore={testoRipete} bind:aperta={aperte.ripete}>
          <div role="radiogroup" {@attach frecce} aria-label={t('Ripeti')} class="segmenti durata">
            <button type="button" role="radio" aria-checked={ripete === 'no'} onclick={() => scegliRipete('no')}>{t('No')}</button>
            <button type="button" role="radio" aria-checked={ripete === 'si'} onclick={() => scegliRipete('si')}>{t('Ogni settimana')}</button>
          </div>
          {#if ripete === 'si'}
            <div class="settimana" role="group" aria-label={t('Giorni della settimana')}>
              {#each GIORNI as g, i (i)}
                <button type="button" class="scelta" aria-label={maiuscola(g)} aria-pressed={giorniScelti.includes(i)} onclick={() => (giorniScelti = commuta(giorniScelti, i))}>{nomeCorto(i)}</button>
              {/each}
            </div>
            <div class="quando intero">
              <CampoData etichetta={t('Fino al')} tipo="date" bind:valore={fineSerie} testo={fineSerie ? dataBreve(daChiave(fineSerie)) : t('Scegli')} />
            </div>
            <p class="spiegazione" role="status"><Icona nome="info" size={16} /><span>{date.length > MASSIMO_DATE ? t('Un evento ricorrente ha al massimo {n} date: anticipa la fine.', { n: MASSIMO_DATE })
              : t('Date in calendario: {n}. Il gruppo riceve una sola notifica.', { n: date.length })}</span></p>
          {/if}
          </RigaCampo>
        {/if}
        {#if giaPreso?.casa.length}
          <p class="attenzione" role="status">
            <strong>{t('Attenzione: quel giorno non è libero.')}</strong>
            {#each giaPreso.casa as e (e.id)}<span>{[e.title, periodo(e)].filter(Boolean).join(' · ')}</span>{/each}
          </p>
        {/if}
        {#if giaPreso?.prove.length && eProva(app.meta, tipo)}
          <p class="gia" role="status">
            <strong>{t('Quel giorno c’è già:')}</strong>
            {#each giaPreso.prove.slice(0, PROVE_IN_VISTA) as e (e.id)}<span>{cosaCe(e)}</span>{/each}
          </p>
          {#if giaPreso.prove.length > PROVE_IN_VISTA}
            <!-- Un elenco lungo spingeva giù il resto del modulo: il resto si apre a richiesta. -->
            <details class="altre">
              <summary>{t('Mostra tutte ({n})', { n: giaPreso.prove.length })}</summary>
              {#each giaPreso.prove.slice(PROVE_IN_VISTA) as e (e.id)}<span>{cosaCe(e)}</span>{/each}
            </details>
          {/if}
        {/if}

        {#if privato}
          <div class="riga-fissa"><span>{t('Per chi')}</span><span class="tenue">{testoPer}</span></div>
        {:else}
          <RigaCampo nome={t('Per chi')} valore={testoPer} bind:aperta={aperte.per}>
          <div class="per">
            <div role="radiogroup" {@attach frecce} aria-label={t('Destinatario')} class="segmenti">
              <button type="button" role="radio" aria-checked={per === 'classe'} onclick={() => (per = 'classe')}>{t('Classe')}</button>
              <button type="button" role="radio" aria-checked={per === 'alunno'} onclick={() => (per = 'alunno')}>{t('Alunno')}</button>
            </div>
            <label class="campo">
              <span class="nascosto">{t('Classe o gruppo')}</span>
              <select bind:value={gruppo} onchange={() => (soggetto = '')}>
                {#each gruppiMiei as g (g.id)}<option value={g.id}>{etichettaGruppo(g)}</option>{/each}
              </select>
            </label>
          </div>
          {#if per === 'alunno'}
            <label class="campo alunno">
              <span class="nascosto">{t('Alunno')}</span>
              <select bind:value={soggetto}>
                <option value="" disabled>{t('Scegli l\'alunno')}</option>
                {#each membri as m (m.id)}<option value={m.id}>{m.name}{m.id === app.utente?.id ? t(' (tu)') : ''}</option>{/each}
              </select>
            </label>
          {/if}
          </RigaCampo>
        {/if}

        <RigaCampo nome={t('Visibilità')} valore={privato ? t('Privato') : t('Pubblico')} bind:aperta={aperte.visibilita}>
        <div role="radiogroup" {@attach frecce} aria-label={t('Visibilità')} class="visibilita">
          {#each [false, true] as p (p)}
            {@const motivo = esistente && esistente.privato !== p ? t('La visibilità non si cambia dopo la creazione.')
              : !p && !gruppiMiei.length ? (alunno ? t('Disponibile solo in un gruppo di lavoro.') : t('Serve far parte di un gruppo.')) : ''}
            <button type="button" role="radio" aria-checked={privato === p} disabled={!!motivo} onclick={() => (privato = p)}>
              <Icona nome={p ? 'lucchetto' : 'globo'} size={20} />
              <span class="nome">{p ? t('Privato') : t('Pubblico')}</span>
              <span class="spiega">{motivo || (p ? t('Lo vedi solo tu. Nessuna notifica agli altri.') : t('Lo vede tutto il gruppo e finisce nell’Inbox di tutti.'))}</span>
              {#if privato === p}<span class="segno" aria-hidden="true"><Icona nome="spunta" size={12} spessore={2.4} /></span>{/if}
            </button>
          {/each}
        </div>
        </RigaCampo>
        {#if privato && !app.sbloccato}
          <button type="button" class="collegamento" onclick={() => (sblocco = true)}>{t('Sblocca con la password per salvare eventi privati')}</button>
        {/if}

        <RigaCampo nome={t('Avviso')} valore={testoAvvisi} bind:aperta={aperte.avvisi}>
        <div class="scelte">
          {#each AVVISI as a (a.id)}
            <button type="button" class="scelta" aria-pressed={avvisi.includes(a.id)} onclick={() => (avvisi = commuta(avvisi, a.id))}>{a.nome}</button>
          {/each}
        </div>
        </RigaCampo>

        <RigaCampo nome={t('Descrizione')} valore={descrizione.trim() || t('Aggiungi')} bind:aperta={aperte.descrizione}>
          <div class="descrizione"><textarea aria-label={t('Descrizione')} rows="3" bind:value={descrizione} maxlength="4000" placeholder={t('Argomenti, pagine, cosa portare…')}></textarea></div>
        </RigaCampo>

        <RigaCampo nome={t('Link')} valore={testoRigaLink} bind:aperta={aperte.link}>
          <div class="link">
            {#each link as l, i (i)}
              <div class="uno">
                <div class="campi">
                  <label class="campo"><span class="nascosto">{t('Indirizzo')}</span><input type="text" inputmode="url" autocapitalize="off" autocorrect="off" spellcheck="false" maxlength="1000" bind:value={l.url} placeholder={t('Incolla l’indirizzo')} /></label>
                  <label class="campo"><span class="nascosto">{t('Nome del link')}</span><input type="text" maxlength="80" bind:value={l.name} placeholder={t('Nome (facoltativo)')} /></label>
                </div>
                {#if l.url || l.name || link.length > 1}
                  <button type="button" aria-label={t('Togli il link')} onclick={() => togliLink(i)}><Icona nome="chiudi" size={18} /></button>
                {/if}
              </div>
            {/each}
            {#if link.length < MASSIMO_LINK}
              <button type="button" class="collegamento" onclick={() => (link = [...link, { url: '', name: '' }])}>{t('Aggiungi un altro link')}</button>
            {/if}
          </div>
        </RigaCampo>

        {#if programmabile}
          <RigaCampo nome={t('Pubblicazione')} valore={testoUscita} bind:aperta={aperte.uscita}>
          <div role="radiogroup" {@attach frecce} aria-label={t('Pubblicazione')} class="segmenti durata">
            <button type="button" role="radio" aria-checked={esce === 'subito'} onclick={() => (esce = 'subito')}>{t('Subito')}</button>
            <button type="button" role="radio" aria-checked={esce === 'poi'} onclick={() => (esce = 'poi')}>{t('Programmata')}</button>
          </div>
          {#if esce === 'poi'}
            <div class="quando date">
              <CampoData etichetta={t('Il giorno')} tipo="date" bind:valore={giornoUscita} testo={giornoUscita ? dataBreve(daChiave(giornoUscita)) : t('Scegli')} />
              <CampoOrario etichetta={t('Alle')} bind:valore={oraUscita} />
            </div>
            {#if tardi}<p class="spiegazione" role="status"><Icona nome="info" size={16} /><span>{t('Uscirà quando l’evento è già iniziato.')}</span></p>{/if}
          {/if}
          </RigaCampo>
        {/if}
      </div>

      {#if dopo.length}
        <div role="radiogroup" {@attach frecce} aria-label={t('Evento ricorrente')} class="segmenti applica">
          <button type="button" role="radio" aria-checked={applica === 'una'} onclick={() => (applica = 'una')}>{t('Solo questa data')}</button>
          <button type="button" role="radio" aria-checked={applica === 'seguenti'} onclick={() => (applica = 'seguenti')}>{t('Anche le successive ({n})', { n: dopo.length })}</button>
        </div>
      {/if}

      {#if proposta}
        <label class="campo"><span class="dato">{t('Nota per chi approva')} <span class="facoltativo">{t('· facoltativa')}</span></span><input bind:value={nota} maxlength="300" placeholder={t('Perché questa modifica?')} /></label>
      {/if}

      <footer>
        <div>
          {#if errore}<p class="errore" id="errore-evento" role="alert">{errore}</p>{/if}
          <p class="spiegazione"><Icona nome="info" size={16} /><span>{app.online ? testi.nota
            : rimandabile ? t('Il server non risponde: l’evento resta su questo dispositivo e parte da solo appena torna.')
            : t('Sei offline: per salvare serve la connessione.')}</span></p>
          <button class="pulsante pieno grande" disabled={occupato || (!app.online && !rimandabile)} aria-busy={occupato}>
            {occupato ? t('Salvo…') : !app.online && rimandabile ? t('Salva e invia dopo') : testi.cta}
          </button>
        </div>
      </footer>
    </form>
  {/if}
</div>

<Sblocco bind:aperto={sblocco} riga={false} />

{#if nuovoTipo}
  <Foglio titolo={t('Nuovo tipo')} onclose={() => (nuovoTipo = false)}>
    <form class="breve" onsubmit={creaTipo}>
      <label class="campo"><span class="dato">{t('Nome')}</span><input bind:value={nomeTipo} required maxlength="40" /></label>
      <Interruttore nome={t('Conta nel grafico')} descrizione={t('I suoi eventi pesano nel grafico della settimana')} attivo={tipoNelGrafico} onchange={(v) => (tipoNelGrafico = v)} />
      {#if erroreTipo}<p class="errore" role="alert">{erroreTipo}</p>{/if}
      <button class="pulsante pieno grande">{t('Aggiungi tipo')}</button>
    </form>
  </Foglio>
{/if}

{#if nuovaMateria}
  <Foglio titolo={personale ? t('Nuova sezione personale') : t('Nuova materia')} onclose={() => (nuovaMateria = false)}>
    <form class="breve" onsubmit={creaMateria}>
      <label class="campo"><span class="dato">{t('Nome')}</span><input bind:value={nomeMateria} required maxlength="40" /></label>
      <label class="colore"><span class="dato">{t('Colore')}</span><input type="color" bind:value={coloreMateria} /></label>
      {#if privato && rappresentante}
        <Interruttore nome={t('Solo per me')} descrizione={t('Spento, la materia è di tutta la classe')} attivo={soloMia} onchange={(v) => (soloMia = v)} />
      {/if}
      {#if erroreMateria}<p class="errore" role="alert">{erroreMateria}</p>{/if}
      <button class="pulsante pieno grande">{personale ? t('Aggiungi sezione') : t('Aggiungi materia')}</button>
    </form>
  </Foglio>
{/if}

<style>
  .pagina { width: 100%; max-width: 620px; margin: 0 auto; min-height: 100dvh; display: flex; flex-direction: column; }
  header { padding: var(--alto) 16px 10px 24px; display: flex; align-items: center; justify-content: space-between; border-bottom: 1px solid var(--filetto); }
  header .dato { font-size: var(--t-xs); letter-spacing: .1em; }
  form { flex: 1; display: flex; flex-direction: column; gap: 24px; padding-top: 18px; }
  form > :not(footer) { margin-left: 24px; margin-right: 24px; }
  .titolo-evento.titolo-evento { font-family: var(--font-titoli); font-size: clamp(30px, 10vw, 38px); line-height: 1.1; padding: 4px 0 8px; }
  .modi { display: flex; flex-wrap: wrap; gap: 16px; padding-top: 12px; }
  .modi button { display: flex; align-items: center; gap: 8px; min-height: 44px; font-size: var(--t-m); }
  .modi span { width: 18px; height: 18px; border-radius: 50%; border: 1.5px solid var(--inchiostro); display: flex; align-items: center; justify-content: center; }
  .modi i { width: 8px; height: 8px; border-radius: 50%; }
  .modi [aria-checked='true'] i { background: var(--inchiostro); }
  /* La data sta su una riga sua: le due ore, con i loro menù, non ci starebbero di fianco sul telefono. */
  .quando { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
  .quando:not(.date) > :global(:first-child) { grid-column: 1 / -1; }
  .quando.intero { grid-template-columns: minmax(0, 1fr); }
  .quando.date { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .settimana { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 4px; margin-bottom: 12px; }
  .settimana .scelta { padding: 0; justify-content: center; }
  .applica > * { min-height: 44px; font-size: var(--t-m); }
  .mia { display: inline-flex; color: var(--attenuato); }
  .durata { margin-bottom: 12px; }
  .durata > * { min-height: 44px; font-size: var(--t-m); }
  .attenzione, .gia { display: flex; flex-direction: column; gap: 2px; margin-top: 12px; padding: 10px 12px; font-size: var(--t-s); line-height: 1.4; overflow-wrap: anywhere; }
  .attenzione { background: #F6CFC4; color: #4A1608; }
  .gia { border: 1px solid var(--filetto); background: var(--superficie); }
  .altre { display: flex; flex-direction: column; font-size: var(--t-s); line-height: 1.4; overflow-wrap: anywhere; }
  .altre summary { min-height: 44px; display: flex; align-items: center; cursor: pointer; color: var(--accento); text-decoration: underline; text-underline-offset: 3px; }
  .altre span { display: block; padding: 0 12px; }
  .per { display: flex; align-items: stretch; gap: 8px; }
  .per .segmenti > * { flex: none; padding: 0 14px; }
  .per .campo { flex: 1; min-width: 0; }
  .alunno { margin-top: 8px; }
  .tenue { color: var(--inchiostro-2); }
  .visibilita { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
  .visibilita button { position: relative; display: flex; flex-direction: column; align-items: flex-start; gap: 6px; padding: 14px 14px 12px; text-align: left; border: 1px solid var(--filetto); min-height: 112px; }
  .visibilita [aria-checked='true'] { border: 1.5px solid var(--inchiostro); background: var(--superficie); }
  .nome { font-family: var(--font-titoli); font-size: var(--t-2xl); line-height: 1; }
  .spiega { font-size: var(--t-s); line-height: 1.35; color: var(--inchiostro-2); }
  .segno { position: absolute; top: 10px; right: 10px; width: 20px; height: 20px; border-radius: 50%; background: var(--inchiostro); color: var(--sfondo); display: flex; align-items: center; justify-content: center; }
  .facoltativo { color: var(--attenuato); text-transform: none; letter-spacing: 0; }
  .descrizione { display: flex; flex-direction: column; }
  .link { display: flex; flex-direction: column; align-items: flex-start; gap: 12px; }
  .uno { display: flex; align-items: center; gap: 4px; width: 100%; }
  .uno .campi { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
  .uno button { flex: none; display: flex; align-items: center; justify-content: center; width: 44px; height: 44px; }
  .righe { display: flex; flex-direction: column; border-top: 1px solid var(--filetto); }
  .riga-fissa { display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 52px; font-size: var(--t-m); border-bottom: 1px solid var(--filetto); }
  .righe .attenzione, .righe .gia { margin: 10px 0; }
  .righe .collegamento { align-self: flex-start; margin: 8px 0; }
  footer { position: sticky; bottom: 0; z-index: 5; margin-top: auto; background: var(--sfondo); border-top: 1px solid var(--filetto); }
  footer div { display: flex; flex-direction: column; gap: 8px; padding: 14px 24px calc(16px + var(--basso)); }
  .spiegazione { display: flex; gap: 8px; align-items: flex-start; font-size: var(--t-s); line-height: 1.4; color: var(--inchiostro-2); }
  .spiegazione :global(svg) { margin-top: 2px; }
  form.breve { padding: 0; gap: 16px; }
  form.breve > * { margin: 0; }
  .colore { display: flex; align-items: center; justify-content: space-between; }
  .colore input { width: 64px; height: 44px; padding: 2px; border: 1px solid var(--filetto); background: var(--superficie); }
</style>
