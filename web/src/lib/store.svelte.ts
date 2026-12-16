// Stato dell'app e azioni che parlano col server.
//
// Offline: l'ultima risposta del server è tenuta nel dispositivo, con gli eventi privati ancora cifrati.
// Gli eventi creati senza server aspettano in coda (coda.ts) e partono quando torna a rispondere.
// La chiave dei dati (DEK) si ottiene con la password; poi il dispositivo la ricorda (non esportabile)
// finché non si esce, così dopo un riavvio gli eventi privati sono già leggibili.
import { t, linguaAttiva, linguaScelta, lingue, scegliLingua } from './i18n';
import { api, ApiError, ascoltaRete, riprendiVista, scordaViste, versioneDi, type Campi, type DatiPubblici, type EventoServer, type Inbox, type Kdf, type Me, type Meta, type Scelte, type StileGrafico, type Theme, type Orario } from './api';
import * as C from './crypto';
import { chiaveRicordata, ricordaChiave, scordaChiave } from './chiave-dispositivo';
import { SENZA_FILTRI, orariAvvisi, type CampiPrivati, type Evento, type Filtri } from './events';
import { allineaNotifiche, esciDalleNotifiche, sospendiNotifiche } from './notifiche.svelte';
import { applyTheme, cacheThemes, cachedThemes, getPrefs, pickTheme, prefsScelte, setPrefs, tipoDi, type Preferenze } from './theme';
import { concilia, daInviare, filtriScelti, graficoScelto, inAttesa, inviate, ricordaFiltri, ricordaGrafico, prossimiScelti, ricordaProssimi, sottoScelto, ricordaSotto, scordaAttesa, scordaFiltri } from './preferenze';
import { questoDispositivo } from './dispositivi';
import { daLeggere } from './letture';
import { conLeMie, conSezione, type Sezione } from './sezioni';
import { accoda, codaDi, raccogliInviati, riprovabile, rispecchiaCoda, segnaErrore, spedisciCoda, svuotaCoda, togliDallaCoda, type InCoda } from './coda';
import { rotta } from './router.svelte';
import { dataBreve, daSecondi } from './dates';

const COPIA = 'th-copia';
const SBLOCCO = 'th-sblocco';
const INBOX_VUOTA: Inbox = { items: [], unread: 0, to_approve: 0 };

export const app = $state({
  utente: null as Me | null,
  meta: null as Meta | null,
  eventi: [] as Evento[],
  /** Eventi privati presenti ma non leggibili finché non si sblocca. */
  bloccati: 0,
  inbox: INBOX_VUOTA,
  /** L'orario della classe, tenuto anche sul dispositivo. */
  orario: null as Orario | null,
  temi: [] as Theme[],
  preferenze: getPrefs(),
  grafico: (graficoScelto() ?? 'linea') as StileGrafico,
  /** Ciò che la persona non vuole vedere: resta nel suo account. */
  filtri: (filtriScelti() ?? { ...SENZA_FILTRI }) as Filtri,
  /** In home, l'elenco dei giorni dopo oggi: la persona può nasconderlo (resta nel suo account); `null` finché non sceglie. */
  prossimi: prossimiScelti(),
  /** In home, sul computer: gli eventi sotto la giornata invece che di lato (resta nel suo account). */
  eventiSotto: sottoScelto() ?? false,
  /** Il server risponde: senza, si guarda la copia salvata e si possono solo creare eventi nuovi. */
  online: navigator.onLine,
  /** Il dispositivo ha una rete: distingue «sei offline» da «il server non risponde». */
  rete: navigator.onLine,
  sbloccato: false,
  /** Appunti personali sugli eventi, già decifrati: evento → testo. Non lasciano mai la memoria. */
  appunti: {} as Record<string, string>,
  ultimaSync: 0,
  avviso: '',
});

ascoltaRete((raggiunto) => (app.online = raggiunto));

let dek: CryptoKey | null = null;
/** Di chi è la chiave già salvata sul dispositivo, per non riscriverla a ogni sincronizzazione. */
let salvataPer = '';
let grezzi: EventoServer[] = [];
/** Cambia a ogni uscita: le risposte arrivate dopo non devono riportare dati sul dispositivo. */
let epoca = 0;

// --- Temi ---
export function riapplicaTema(): void {
  const t = pickTheme(app.temi, app.preferenze);
  if (t) applyTheme(t, tipoDi(app.preferenze, matchMedia('(prefers-color-scheme: dark)').matches));
}

/** Cambia a ogni scelta fatta qui: una sincronizzazione partita prima non deve annullarla. */
let scelteFatte = 0;

function usaPreferenze(p: Partial<Preferenze>): void {
  app.preferenze = { ...app.preferenze, ...p };
  setPrefs($state.snapshot(app.preferenze));
  riapplicaTema();
}

export function scegliPreferenze(p: Partial<Preferenze>): void {
  scelteFatte++;
  usaPreferenze(p);
  const scelte: Scelte = { ...(p.tema ? { theme: p.tema } : {}), ...(p.modo ? { mode: p.modo } : {}) };
  daInviare(scelte);
  if (app.utente) void invia(scelte);
}

function usaGrafico(s: StileGrafico): void {
  app.grafico = s;
  ricordaGrafico(s);
}

export function scegliGrafico(s: StileGrafico): void {
  scelteFatte++;
  usaGrafico(s);
  daInviare({ chart: s });
  if (app.utente) void invia({ chart: s });
}

function usaProssimi(v: boolean): void {
  app.prossimi = v;
  ricordaProssimi(v);
}

export function scegliProssimi(v: boolean): void {
  scelteFatte++;
  usaProssimi(v);
  daInviare({ upcoming: v });
  if (app.utente) void invia({ upcoming: v });
}

function usaSotto(v: boolean): void {
  app.eventiSotto = v;
  ricordaSotto(v);
}

export function scegliSotto(v: boolean): void {
  scelteFatte++;
  usaSotto(v);
  daInviare({ events_below: v });
  if (app.utente) void invia({ events_below: v });
}

function usaFiltri(f: Filtri): void {
  app.filtri = f;
  ricordaFiltri(f);
}

/** I filtri cambiano a raffica: si mandano uno alla volta, così al server resta l'ultimo. */
let invioFiltri: Promise<void> = Promise.resolve();
export function scegliFiltri(f: Filtri): void {
  scelteFatte++;
  const filtri: Filtri = { tipi: [...f.tipi], materie: [...f.materie], visibilita: f.visibilita };
  usaFiltri(filtri);
  daInviare({ filters: filtri });
  if (app.utente) invioFiltri = invioFiltri.then(() => invia({ filters: filtri }));
}

export async function cambiaLingua(id: string): Promise<void> {
  if (id === linguaAttiva()) return;
  scelteFatte++;
  daInviare({ language: id });
  // Prima di ricaricare si prova a dirlo al server; se non risponde parte alla prossima sincronizzazione.
  if (app.utente && app.online) await Promise.race([invia({ language: id }), new Promise((ok) => setTimeout(ok, 2000))]);
  scegliLingua(id);
}

async function invia(scelte: Scelte): Promise<void> {
  try { await api.salvaScelte(scelte); inviate(scelte); } catch { /* si riprova alla prossima sincronizzazione */ }
}

/** Porta qui le scelte fatte su altri dispositivi e manda al server quelle che non ha. */
function allineaScelte(server: Scelte): void {
  const qui = prefsScelte();
  const lingua = linguaScelta();
  const grafico = graficoScelto();
  const filtri = filtriScelti();
  const prossimi = prossimiScelti();
  const sotto = sottoScelto();
  const { valgono, invia: daMandare } = concilia(server, inAttesa(), {
    ...(qui ? { theme: qui.tema, mode: qui.modo } : {}), ...(lingua ? { language: lingua } : {}), ...(grafico ? { chart: grafico } : {}), ...(filtri ? { filters: filtri } : {}), ...(prossimi !== null ? { upcoming: prossimi } : {}), ...(sotto !== null ? { events_below: sotto } : {}),
  });
  if (Object.keys(daMandare).length) void invia(daMandare);
  const tema = valgono.theme ?? app.preferenze.tema;
  const modo = valgono.mode ?? app.preferenze.modo;
  if (tema !== app.preferenze.tema || modo !== app.preferenze.modo) usaPreferenze({ tema, modo });
  if (valgono.chart && valgono.chart !== app.grafico) usaGrafico(valgono.chart);
  if (valgono.upcoming !== undefined && valgono.upcoming !== app.prossimi) usaProssimi(valgono.upcoming);
  if (valgono.events_below !== undefined && valgono.events_below !== app.eventiSotto) usaSotto(valgono.events_below);
  if (valgono.filters && JSON.stringify(valgono.filters) !== JSON.stringify(app.filtri)) usaFiltri(valgono.filters);
  const nuova = valgono.language;
  // Cambiare lingua ricarica: mai mentre si sta scrivendo un evento.
  if (nuova && nuova !== linguaAttiva() && lingue().some((l) => l.id === nuova) && !['nuovo', 'modifica'].includes(rotta.nome)) scegliLingua(nuova);
}

/** Per chi ha già fatto presente al server che dispositivo è. */
let descritto = '';
async function descriviQuesto(utente: string): Promise<void> {
  if (descritto === utente) return;
  descritto = utente;
  try { await api.descriviDispositivo(await questoDispositivo()); } catch { descritto = ''; }
}

export async function caricaTemi(): Promise<void> {
  try {
    app.temi = (await api.themes()).themes;
    cacheThemes($state.snapshot(app.temi));
  } catch {
    app.temi = cachedThemes(); // offline: ultima lista nota
  }
  riapplicaTema();
}

// --- Messaggi ---
let timerAvviso: ReturnType<typeof setTimeout> | undefined;
export function avvisa(testo: string): void {
  app.avviso = testo;
  clearTimeout(timerAvviso);
  timerAvviso = setTimeout(() => (app.avviso = ''), 4500);
}

export const messaggio = (e: unknown): string =>
  e instanceof ApiError && e.status === 429 ? t('Troppi tentativi. Riprova tra {n} secondi.', { n: e.retryAfter ?? 60 })
  : e instanceof Error ? maiuscolaFrase(t(e.message)) : t('Errore sconosciuto');
const maiuscolaFrase = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

// --- Memoria del dispositivo ---
const leggi = <T>(k: string): T | null => { try { return JSON.parse(localStorage.getItem(k) ?? 'null') as T; } catch { return null; } };
const scrivi = (k: string, v: unknown) => { try { localStorage.setItem(k, JSON.stringify(v)); } catch { /* spazio esaurito */ } };
const cancella = (k: string) => { try { localStorage.removeItem(k); } catch { /* ignora */ } };

/** Su questo dispositivo l'app era già in uso quando è stata aperta. */
export const appGiaUsata = leggi<unknown>(COPIA) !== null;

const NOVITA_LETTE = 'th-novita';
const segnoNovita = (versione: string) => `${app.utente?.id}:${versione}`;
export const novitaLetta = (versione: string): boolean =>
  app.utente?.settings?.news === versione || leggi<string>(NOVITA_LETTE) === segnoNovita(versione);
/** Vale per la persona, su tutti i suoi dispositivi. */
export function novitaLette(versione: string): void {
  if (!app.utente) return;
  scrivi(NOVITA_LETTE, segnoNovita(versione));
  daInviare({ news: versione });
  if (app.online) void invia({ news: versione });
}

interface Copia {
  utente: Me; meta: Meta; eventi: EventoServer[]; inbox: Inbox; orario?: Orario | null; at: number;
  /** I segni delle risposte contenute qui: al prossimo avvio si chiede solo ciò che è cambiato. */
  versioni?: Partial<Record<'utente' | 'meta' | 'eventi' | 'inbox' | 'orario', string>>;
}
interface Sblocco { username: string; kdf_salt: string; kdf: Kdf; wrapped_key: string }

// --- Eventi ---
/** Decifra gli eventi privati (se si può) e ricostruisce la lista mostrata. */
async function componi(): Promise<void> {
  const inizio = epoca;
  // `null` finché il profilo non si può leggere.
  const mie = await leggiProfilo().then((p) => (p === null ? null : (p.sezioni ?? [])));
  if (inizio !== epoca) return;
  if (app.meta) app.meta.tags = conLeMie(app.meta.tags, mie ?? []);
  const note = new Set(app.meta?.tags.map((m) => m.id));
  /** Una sezione (o materia) eliminata lascia l'evento privato senza: il server non può farlo per noi. */
  const materiaDiPrivato = (privato: boolean, id: string | null) => (privato && mie !== null && app.meta && id && !note.has(id) ? null : id);
  const pronti: Evento[] = [];
  let bloccati = 0;
  for (const g of grezzi) {
    let campi: Campi | null = g.data;
    if (g.visibility === 'private') {
      campi = null;
      if (dek && g.payload) {
        try { campi = await C.decryptJson<Campi>(dek, g.payload, `event:${g.id}`); } catch { /* blob illeggibile */ }
      }
      if (!campi) { bloccati++; continue; }
    }
    if (!campi) continue;
    pronti.push({
      title: campi.title, description: campi.description ?? null, tag_id: materiaDiPrivato(g.visibility === 'private', campi.tag_id ?? null), label_id: campi.label_id ?? null,
      sub_kind: campi.sub_kind ?? null, starts_at: campi.starts_at, ends_at: campi.ends_at ?? null, alerts: campi.alerts ?? [], links: campi.links ?? [],
      id: g.id, privato: g.visibility === 'private', rev: g.rev, owner_id: g.owner_id,
      group_id: g.data?.group_id ?? null, subject_id: g.data?.subject_id ?? null,
      created_at: g.created_at, updated_at: g.updated_at, created_by: g.created_by, updated_by: g.updated_by,
      approved_by: g.approved_by, proposed: g.proposed, publish_at: g.publish_at ?? null, turns: g.turns ?? null,
      serie: g.visibility === 'private' ? ((campi as CampiPrivati).serie ?? null) : (g.series_id ?? null),
    });
  }
  const utente = app.utente;
  const arrivati = new Set(grezzi.map((g) => g.id));
  for (const v of utente ? codaDi(utente.id).filter((v) => !arrivati.has(v.id)) : []) {
    let campi: Campi | null = v.privato ? null : v.dati;
    if (v.privato && dek) {
      try { campi = await C.decryptJson<Campi>(dek, v.payload, `event:${v.id}`); } catch { /* blob illeggibile */ }
    }
    if (!campi) { bloccati++; continue; }
    const io = { id: utente!.id, name: utente!.display_name, role: utente!.role };
    pronti.push({
      title: campi.title, description: campi.description, tag_id: materiaDiPrivato(v.privato, campi.tag_id), label_id: campi.label_id,
      sub_kind: campi.sub_kind, starts_at: campi.starts_at, ends_at: campi.ends_at, alerts: campi.alerts, links: campi.links ?? [],
      id: v.id, privato: v.privato, rev: 0, owner_id: io.id,
      group_id: v.privato ? null : v.dati.group_id, subject_id: v.privato ? null : v.dati.subject_id,
      created_at: v.creato, updated_at: v.creato, created_by: io, updated_by: io, approved_by: null, proposed: false,
      publish_at: v.privato ? null : (v.publish_at ?? null), serie: v.privato ? ((campi as CampiPrivati).serie ?? null) : (v.serie ?? null), attesa: { errore: v.errore ?? null },
    });
  }
  if (inizio !== epoca) return;
  app.eventi = pronti.sort((a, b) => a.starts_at - b.starts_at);
  app.bloccati = bloccati;
}

/** Scarica tutto dal server. Se il server non risponde restano i dati già presenti. */
export async function sincronizza(): Promise<void> {
  const inizio = epoca;
  const scelteAllora = scelteFatte;
  try {
    // L'orario si scarica con il resto, per averlo anche senza server; se non arriva resta quello di prima.
    const [utente, meta, ev, inbox, orario] = await Promise.all([api.me(), api.meta(), api.eventi(), api.inbox(), api.orario().catch(() => undefined)]);
    if (inizio !== epoca) return;
    // Un altro utente sullo stesso dispositivo: la chiave in memoria non è la sua.
    if (app.utente && app.utente.id !== utente.id) blocca();
    // Le sezioni già lette restano al loro posto finché non si ricompone.
    const mie = app.utente?.id === utente.id ? (app.meta?.tags.filter((m) => m.mia) ?? []) : [];
    app.utente = utente; app.meta = { ...meta, tags: conLeMie(meta.tags, mie) }; app.inbox = inbox; grezzi = ev.events;
    const precedente = leggi<Copia>(COPIA);
    app.orario = utente.role === 'admin' ? null : (orario ?? app.orario ?? precedente?.orario ?? null);
    const versioni = {
      utente: versioneDi(utente), meta: versioneDi(meta), eventi: versioneDi(ev), inbox: versioneDi(inbox),
      // Se l'orario non è arrivato resta quello di prima, con il suo segno.
      orario: orario ? versioneDi(orario) : precedente?.versioni?.orario,
    };
    app.ultimaSync = Date.now(); app.online = true;
    allineaSblocco(utente);
    scrivi(COPIA, { utente, meta, eventi: ev.events, inbox, orario: app.orario, at: app.ultimaSync, versioni } satisfies Copia);
    await allineaChiave(utente.id);
    const spediti = await raccogliInviati();
    await componi();
    if (inizio !== epoca) return;
    void leggiAppunti(inizio);
    if (spediti && inizio === epoca) avvisaInviati(spediti);
    // Il server risponde: partono gli eventi rimasti in attesa, poi si rilegge tutto.
    if (await inviaAttesa(utente.id)) return await sincronizza();
    void allineaNotifiche(utente.id, utente.role);
    void descriviQuesto(utente.id);
    if (scelteAllora === scelteFatte) allineaScelte(utente.settings ?? {});
  } catch (e) {
    if (e instanceof ApiError && e.status === 401) { await dimentica(); return; }
    if (e instanceof ApiError && e.status === 0) { app.online = false; return; }
    throw e;
  }
}

/** Se il nome è stato cambiato altrove, lo sblocco senza server deve riconoscere ancora la stessa persona. */
function allineaSblocco(utente: Me): void {
  const prima = leggi<Copia>(COPIA)?.utente;
  const salvato = leggi<Sblocco>(SBLOCCO);
  if (salvato && prima?.id === utente.id && salvato.username === prima.username && prima.username !== utente.username) scrivi(SBLOCCO, { ...salvato, username: utente.username });
}

/** Avvio: sessione valida, oppure copia sul dispositivo se il server non c'è. */
export async function riprendi(): Promise<boolean> {
  // Anche gli eventi rimasti in attesa da prima di un aggiornamento passano al service worker.
  void rispecchiaCoda();
  const copia = leggi<Copia>(COPIA);
  if (copia) {
    riprendiVista('/api/me', copia.versioni?.utente, copia.utente);
    riprendiVista('/api/meta', copia.versioni?.meta, copia.meta);
    riprendiVista('/api/events', copia.versioni?.eventi, { events: copia.eventi });
    riprendiVista('/api/inbox', copia.versioni?.inbox, copia.inbox);
    riprendiVista('/api/timetable', copia.versioni?.orario, copia.orario);
  }
  // Se si sa già che il server non risponde non si aspetta un'altra volta.
  if (app.online) {
    try {
      await sincronizza();
    } catch { /* errore del server: si prova con la copia */ }
  }
  if (!app.utente && copia && !app.online) {
    app.utente = copia.utente; app.meta = copia.meta; app.inbox = copia.inbox; app.orario = copia.orario ?? null; grezzi = copia.eventi; app.ultimaSync = copia.at;
    await allineaChiave(copia.utente.id);
    await componi();
  }
  return app.utente !== null;
}

// --- Accesso ---
export async function accedi(username: string, password: string): Promise<void> {
  const pre = await api.prelogin(username);
  const { authKey, wrapKey } = await C.deriveKeys(password, C.b64.dec(pre.kdf_salt), pre.kdf);
  const res = await api.login(username, authKey);
  const grezza = await C.unwrapDek(wrapKey, res.wrapped_key);
  const prova = await C.recoveryProof(grezza);
  await usaChiave(grezza);
  scrivi(SBLOCCO, { username: res.user.username, kdf_salt: pre.kdf_salt, kdf: pre.kdf, wrapped_key: res.wrapped_key } satisfies Sblocco);
  await sincronizza();
  await attivaRecupero(authKey, prova);
}

/** Gli account nati prima della 0.9 registrano la prova per il recupero appena si ha la password in mano. */
async function attivaRecupero(auth_key: string, recovery_proof: string): Promise<void> {
  if (app.utente?.recovery_ready !== false || !app.online) return;
  try { await api.salvaRecupero({ auth_key, recovery_proof }); await sincronizza(); } catch { /* si riprova al prossimo accesso */ }
}

/** Le chiavi di un nuovo account, calcolate sul dispositivo. */
export async function preparaChiavi(password: string, kdf: Kdf | undefined) {
  const salt = C.randomBytes(16);
  const { authKey, wrapKey } = await C.deriveKeys(password, salt, kdf);
  const nuova = C.newDek();
  const recupero = C.newRecoveryKey();
  return {
    dek: nuova,
    recupero: recupero.text,
    kdf_salt: C.b64.enc(salt),
    account: {
      auth_key: authKey, kdf_salt: C.b64.enc(salt),
      wrapped_key: await C.wrapDek(wrapKey, nuova),
      recovery_wrapped_key: await C.wrapDek(await C.recoveryWrapKey(recupero.bytes), nuova),
      recovery_proof: await C.recoveryProof(nuova),
    },
  };
}

export async function usaChiave(grezza: Uint8Array, ricorda?: Sblocco): Promise<void> {
  dek = await C.dataKey(grezza);
  grezza.fill(0);
  app.sbloccato = true;
  if (ricorda) scrivi(SBLOCCO, ricorda);
  // Entrando da zero l'utente non è ancora noto: la si salva alla prima sincronizzazione.
  salvataPer = '';
  if (app.utente) await allineaChiave(app.utente.id);
  await componi();
  void leggiAppunti(epoca);
}

/** Salva sul dispositivo la chiave appena ottenuta, oppure riprende quella salvata prima. */
async function allineaChiave(utente: string): Promise<void> {
  const inizio = epoca;
  if (dek) {
    if (salvataPer !== utente && (await ricordaChiave(utente, dek))) salvataPer = utente;
    // Uscita mentre si salvava: sul dispositivo non deve restare nulla.
    if (inizio !== epoca) await scordaChiave();
    return;
  }
  const trovata = await chiaveRicordata(utente);
  if (!trovata || inizio !== epoca) return;
  dek = trovata; salvataPer = utente; app.sbloccato = true;
}

/** Riapre gli eventi privati con la password: online rifà l'accesso, offline usa i dati tenuti sul dispositivo. */
export async function sblocca(password: string): Promise<void> {
  const utente = app.utente;
  if (!utente) return;
  const salvato = leggi<Sblocco>(SBLOCCO);
  if (salvato && salvato.username === utente.username) {
    const { authKey, wrapKey } = await C.deriveKeys(password, C.b64.dec(salvato.kdf_salt), salvato.kdf);
    let grezza: Uint8Array | null = null;
    try { grezza = await C.unwrapDek(wrapKey, salvato.wrapped_key); }
    catch { if (!app.online) throw new Error(t('Password errata.')); } // forse è cambiata: si chiede al server
    if (grezza) {
      const prova = await C.recoveryProof(grezza);
      await usaChiave(grezza);
      await attivaRecupero(authKey, prova);
      return;
    }
  }
  if (!app.online) throw new Error(t('Per sbloccare la prima volta serve la connessione.'));
  try { await accedi(utente.username, password); }
  catch (e) { throw e instanceof ApiError && e.status === 401 ? new Error(t('Password errata.')) : e; }
}

function blocca(): void { dek = null; app.appunti = {}; salvataPer = ''; app.sbloccato = false; }

/** Toglie dal dispositivo tutto ciò che appartiene all'utente. */
async function dimentica(): Promise<void> {
  epoca++;
  blocca();
  sospendiNotifiche();
  descritto = '';
  grezzi = [];
  app.utente = null; app.meta = null; app.eventi = []; app.bloccati = 0; app.inbox = INBOX_VUOTA; app.orario = null;
  app.filtri = { ...SENZA_FILTRI };
  app.prossimi = null;
  app.eventiSotto = false;
  scordaFiltri();
  cancella(COPIA); cancella(SBLOCCO);
  scordaViste();
  await scordaChiave();
}

export async function esci(): Promise<void> {
  const chi = app.utente?.id;
  try { await api.logout(); } catch { /* sessione già scaduta o server irraggiungibile */ }
  await esciDalleNotifiche();
  await dimentica();
  // Solo uscendo apposta: la lingua scelta nella pagina di accesso deve arrivare al server.
  scordaAttesa();
  if (chi) svuotaCoda(chi);
}

// --- Appunti sugli eventi ---
/** Scarica e decifra gli appunti personali; senza chiave restano nascosti. */
async function leggiAppunti(inizio: number): Promise<void> {
  if (!dek) return;
  try {
    const { appunti } = await api.appunti();
    const letti: Record<string, string> = {};
    for (const a of appunti) {
      try { letti[a.event_id] = (await C.decryptJson<{ testo: string }>(dek, a.payload, `appunti:${a.event_id}`)).testo; } catch { /* illeggibile */ }
    }
    if (inizio === epoca) app.appunti = letti;
  } catch { /* offline: restano quelli già letti */ }
}

/** Salva (o, se vuoti, cancella) gli appunti di un evento. */
export async function salvaAppunti(eventId: string, testo: string): Promise<void> {
  if (!dek) throw new Error(t('Sblocca gli eventi privati con la tua password.'));
  const pulito = testo.trim();
  if (!pulito) {
    await api.eliminaAppunti(eventId);
    const { [eventId]: _, ...resto } = app.appunti; app.appunti = resto;
    return;
  }
  await api.salvaAppunti(eventId, await C.encryptJson(dek, { testo: pulito }, `appunti:${eventId}`));
  app.appunti = { ...app.appunti, [eventId]: pulito };
}

// --- Password ---
/** La chiave dei dati in chiaro, aperta con la password attuale: chi la riceve deve azzerarla. */
async function apriDek(password: string) {
  const pre = await api.prelogin(app.utente!.username);
  const { authKey, wrapKey } = await C.deriveKeys(password, C.b64.dec(pre.kdf_salt), pre.kdf);
  const { wrapped_key } = await api.mieChiavi(authKey);
  return { authKey, kdf: pre.kdf, grezza: await C.unwrapDek(wrapKey, wrapped_key) };
}

/** Le chiavi che proteggono `grezza` con una password nuova. */
async function chiaviPer(password: string, grezza: Uint8Array, kdf: Kdf) {
  const salt = C.randomBytes(16);
  const { authKey, wrapKey } = await C.deriveKeys(password, salt, kdf);
  return { authKey, kdf_salt: C.b64.enc(salt), wrapped_key: await C.wrapDek(wrapKey, grezza) };
}

export async function cambiaPassword(attuale: string, nuova: string): Promise<void> {
  const { authKey, kdf, grezza } = await apriDek(attuale);
  try {
    const k = await chiaviPer(nuova, grezza, kdf);
    await api.cambiaPassword({ auth_key: authKey, new_auth_key: k.authKey, kdf_salt: k.kdf_salt, wrapped_key: k.wrapped_key, recovery_proof: await C.recoveryProof(grezza) });
    scrivi(SBLOCCO, { username: app.utente!.username, kdf_salt: k.kdf_salt, kdf, wrapped_key: k.wrapped_key } satisfies Sblocco);
  } finally { grezza.fill(0); }
  await sincronizza().catch(() => {});
}

/** Sostituisce la chiave di recupero: quella di prima non vale più. Restituisce la nuova, da mostrare una volta. */
export async function nuovaChiaveRecupero(password: string): Promise<string> {
  const { authKey, grezza } = await apriDek(password);
  try {
    const chiave = C.newRecoveryKey();
    await api.salvaRecupero({
      auth_key: authKey, recovery_proof: await C.recoveryProof(grezza),
      recovery_wrapped_key: await C.wrapDek(await C.recoveryWrapKey(chiave.bytes), grezza),
    });
    // La chiave è già salvata: un errore qui non deve impedire di mostrarla.
    await sincronizza().catch(() => {});
    return chiave.text;
  } finally { grezza.fill(0); }
}

/** Password dimenticata: la chiave di recupero apre la chiave dei dati, che si richiude con quella nuova. */
export async function recuperaConChiave(username: string, chiave: string, nuova: string): Promise<void> {
  const ingresso = await C.recoveryWrapKey(C.parseRecoveryKey(chiave));
  const { recovery_wrapped_key } = await api.avviaRecupero(username);
  let grezza: Uint8Array;
  try { grezza = await C.unwrapDek(ingresso, recovery_wrapped_key); }
  catch { throw new Error(t('Nome o chiave di recupero non corretti.')); }
  try {
    const pre = await api.prelogin(username);
    const k = await chiaviPer(nuova, grezza, pre.kdf);
    await api.recupera({ username, recovery_proof: await C.recoveryProof(grezza), auth_key: k.authKey, kdf_salt: k.kdf_salt, wrapped_key: k.wrapped_key });
  } finally { grezza.fill(0); }
}

/** Persi password e chiave: con il codice dell'admin nascono chiavi nuove. Restituisce la chiave di recupero. */
export async function reimpostaConCodice(username: string, code: string, nuova: string): Promise<string> {
  const pre = await api.prelogin(username);
  const k = await preparaChiavi(nuova, pre.kdf);
  k.dek.fill(0);
  const { auth_key, kdf_salt, wrapped_key, recovery_wrapped_key, recovery_proof } = k.account;
  await api.reimposta({ username, code, auth_key, kdf_salt, wrapped_key, recovery_wrapped_key, recovery_proof });
  return k.recupero;
}

/** Fa uscire un altro dispositivo (o tutti gli altri): serve la password. */
export async function disconnetti(password: string, id?: string): Promise<void> {
  const pre = await api.prelogin(app.utente!.username);
  const { authKey } = await C.deriveKeys(password, C.b64.dec(pre.kdf_salt), pre.kdf);
  await api.disconnetti(authKey, id);
  await sincronizza().catch(() => {});
}

// --- Scritture sugli eventi ---
export type Destinazione =
  | { privato: true }
  /** `publish_at`: l'ora in cui pubblicarlo; 0 pubblica subito uno programmato; assente lascia com'è. */
  | { privato: false; group_id: string; subject_id: string | null; nota?: string; publish_at?: number };

const nuovoId = () => [...C.randomBytes(16)].map((b) => b.toString(16).padStart(2, '0')).join('');

async function cifra(id: string, campi: CampiPrivati): Promise<string> {
  if (!dek) throw new Error(t('Sblocca gli eventi privati con la tua password.'));
  return C.encryptJson(dek, campi, `event:${id}`);
}

/** Manda al server un evento creato qui. Ripeterlo non crea doppioni. */
async function spedisci(v: InCoda) {
  if (!v.privato) return api.creaPubblico(v.id, v.dati, v.nota, v.publish_at, v.serie);
  const esito = await api.creaPrivato(v.id, v.payload);
  // Il server non può leggere l'evento: le ore degli avvisi gliele dice il dispositivo.
  if (v.promemoria.length) await api.promemoria(v.id, v.promemoria).catch((e) => { if (riprovabile(e)) throw e; });
  return esito;
}

const avvisaInviati = (n: number) =>
  avvisa(n === 1 ? t('L’evento in attesa è stato inviato.') : t('{n} eventi in attesa sono stati inviati.', { n }));

let inInvio = false;
/** Svuota la coda dell'utente e restituisce quanti eventi sono arrivati. */
async function inviaAttesa(utente: string): Promise<number> {
  if (inInvio || !codaDi(utente).some((v) => v.errore === undefined)) return 0;
  inInvio = true;
  const inizio = epoca;
  try {
    const n = await spedisciCoda(utente, spedisci, messaggio, () => inizio === epoca);
    await componi();
    if (n && inizio === epoca) avvisaInviati(n);
    return n;
  } finally { inInvio = false; }
}

/** La voce da mettere in coda per un evento nuovo, o ancora in attesa. */
async function voceDi(id: string, campi: Campi, destinazione: Destinazione, serie?: string | null): Promise<InCoda> {
  const comune = { id, utente: app.utente!.id, creato: Math.floor(Date.now() / 1000) };
  return destinazione.privato
    ? { ...comune, privato: true, payload: await cifra(id, serie ? { ...campi, serie } : campi), promemoria: orariAvvisi(campi.starts_at, campi.alerts) }
    : {
        ...comune, privato: false, nota: destinazione.nota, publish_at: destinazione.publish_at || undefined, serie: serie ?? undefined,
        dati: { ...campi, group_id: destinazione.group_id, subject_id: destinazione.subject_id },
      };
}

const PIENO = () => new Error(t('Il dispositivo non riesce a salvare l’evento: libera un po’ di spazio.'));

/** Un evento nuovo, o ancora in attesa: parte subito se il server risponde, altrimenti resta sul dispositivo. */
async function crea(id: string, campi: Campi, destinazione: Destinazione, serie?: string | null) {
  const voce = await voceDi(id, campi, destinazione, serie);
  if (app.online) {
    try {
      const esito = await spedisci(voce);
      togliDallaCoda(id);
      await sincronizza();
      return esito.status;
    } catch (e) {
      if (!(e instanceof ApiError && e.status === 0)) throw e;
    }
  }
  if (!accoda(voce)) throw PIENO();
  await componi();
  return 'queued' as const;
}

export type Orari = Pick<Campi, 'starts_at' | 'ends_at'>;

/**
 * Un evento ricorrente: tutte le date passano dalla coda, così se il server smette di rispondere a metà
 * le altre partono più tardi.
 */
export async function creaSerie(date: Orari[], campi: Campi, destinazione: Destinazione) {
  const utente = app.utente!.id, serie = nuovoId(), ids: string[] = [];
  const annulla = () => ids.forEach(togliDallaCoda);
  for (const d of date) {
    const voce = await voceDi(nuovoId(), { ...campi, ...d }, destinazione, serie);
    if (!accoda(voce)) { annulla(); throw PIENO(); }
    ids.push(voce.id);
  }
  if (app.online && !inInvio) {
    inInvio = true;
    const inizio = epoca;
    try { await spedisciCoda(utente, spedisci, messaggio, () => inizio === epoca); } finally { inInvio = false; }
  }
  const restano = codaDi(utente).filter((v) => ids.includes(v.id));
  // Rifiutate tutte: il motivo si dice subito, nel modulo ancora aperto.
  if (restano.length === ids.length && restano.every((v) => v.errore !== undefined)) {
    annulla();
    await componi();
    throw new Error(restano[0]!.errore);
  }
  if (app.online) await sincronizza().catch(() => {});
  await componi();
  return restano.length ? 'queued' as const : destinazione.privato ? 'saved' as const : 'published' as const;
}

/** I campi di un evento già mostrato. */
const campiDi = (e: Evento): Campi => ({
  title: e.title, description: e.description, tag_id: e.tag_id, label_id: e.label_id, sub_kind: e.sub_kind,
  starts_at: e.starts_at, ends_at: e.ends_at, alerts: $state.snapshot(e.alerts), links: $state.snapshot(e.links ?? []),
});

/** Quello che è cambiato fra `prima` e `dopo`, date escluse: è ciò che passa alle date successive. */
function cambiati(prima: Campi, dopo: Campi): Partial<Campi> {
  const chiavi = ['title', 'description', 'tag_id', 'label_id', 'sub_kind', 'alerts', 'links'] as const;
  return Object.fromEntries(chiavi.filter((k) => JSON.stringify(prima[k]) !== JSON.stringify(dopo[k])).map((k) => [k, dopo[k]]));
}

async function aggiornaPrivato(e: Evento, campi: Campi) {
  const esito = await api.modifica(e.id, { rev: e.rev, payload: await cifra(e.id, e.serie ? { ...campi, serie: e.serie } : campi) });
  if (campi.alerts.length || e.alerts.length) {
    await api.promemoria(e.id, orariAvvisi(campi.starts_at, campi.alerts)).catch(() => { /* l'evento è salvato comunque */ });
  }
  return esito;
}

/** Dice quali date di un evento ricorrente sono state cambiate da altri, se è per quello che non si è salvato. */
async function spiegaDateCambiate(viste: { id: string; rev: number }[]): Promise<void> {
  await sincronizza();
  const cambiate = viste.flatMap((v) => app.eventi.filter((e) => e.id === v.id && e.rev !== v.rev));
  if (!cambiate.length) return;
  const date = cambiate.map((e) => dataBreve(daSecondi(e.starts_at))).join(', ');
  throw new Error(t('Non ho salvato niente: nel frattempo sono state modificate queste date: {date}. Riapri l’evento e riprova.', { date }));
}

/** `date`: le date successive di un evento ricorrente che prendono le stesse modifiche, con i loro nuovi orari. */
export async function salvaEvento(esistente: Evento | null, campi: Campi, destinazione: Destinazione, date: ({ evento: Evento } & Orari)[] = []) {
  if (!esistente) return crea(nuovoId(), campi, destinazione);
  const modifiche = cambiati(campiDi(esistente), campi);
  const successive = date.map((d) => ({ evento: d.evento, campi: { ...campiDi(d.evento), ...modifiche, starts_at: d.starts_at, ends_at: d.ends_at } }));
  /** Quelle ancora sul dispositivo si riscrivono in coda. */
  const inAttesa = async () => {
    for (const s of successive) if (s.evento.attesa) await crea(s.evento.id, s.campi, destinazione, s.evento.serie);
  };
  const arrivate = successive.filter((s) => !s.evento.attesa);
  if (esistente.attesa) {
    if (!codaDi(app.utente!.id).some((v) => v.id === esistente.id)) throw new Error(t('Nel frattempo l’evento è stato inviato: riaprilo per modificarlo.'));
    const stato = await crea(esistente.id, campi, destinazione, esistente.serie);
    await inAttesa();
    return stato;
  }
  let esito;
  if (destinazione.privato) {
    esito = await aggiornaPrivato(esistente, campi);
    for (const s of arrivate) await aggiornaPrivato(s.evento, s.campi);
  } else {
    const data: DatiPubblici = { ...campi, group_id: destinazione.group_id, subject_id: destinazione.subject_id };
    const following = arrivate.map((s) => ({ id: s.evento.id, rev: s.evento.rev, starts_at: s.campi.starts_at, ends_at: s.campi.ends_at }));
    try {
      esito = await api.modifica(esistente.id, { rev: esistente.rev, data, note: destinazione.nota, publish_at: destinazione.publish_at, following: following.length ? following : undefined });
    } catch (e) {
      if (e instanceof ApiError && e.status === 409 && following.length) await spiegaDateCambiate(following);
      throw e;
    }
  }
  await inAttesa();
  await sincronizza();
  return esito.status;
}

/** `successive`: le altre date di un evento ricorrente da eliminare insieme a questa. */
export async function eliminaEvento(e: Evento, nota?: string, successive: Evento[] = []) {
  const tutte = [e, ...successive];
  // Mai arrivati al server: spariscono solo da qui.
  for (const x of tutte) if (x.attesa) togliDallaCoda(x.id);
  const arrivate = tutte.filter((x) => !x.attesa);
  if (!arrivate.length) { await componi(); return 'saved' as const; }
  let esito;
  if (e.privato) {
    for (const x of arrivate) esito = await api.elimina(x.id, x.rev);
  } else {
    // Delle pubbliche basta la prima: il server toglie anche quelle dopo, con una sola notizia.
    esito = await api.elimina(arrivate[0]!.id, arrivate[0]!.rev, nota, successive.length ? true : undefined);
  }
  await sincronizza();
  return esito!.status;
}

/** Pubblica subito un evento programmato. */
export async function pubblicaOra(e: Evento): Promise<void> {
  const data: DatiPubblici = {
    title: e.title, description: e.description, tag_id: e.tag_id, label_id: e.label_id, sub_kind: e.sub_kind,
    starts_at: e.starts_at, ends_at: e.ends_at, alerts: $state.snapshot(e.alerts), links: $state.snapshot(e.links ?? []), group_id: e.group_id!, subject_id: e.subject_id,
  };
  await api.modifica(e.id, { rev: e.rev, data, publish_at: 0 });
  await sincronizza();
}

/** Ritenta l'invio di un evento che il server aveva rifiutato. */
export async function ritentaInvio(e: Evento): Promise<void> {
  segnaErrore(e.id, undefined);
  await componi();
  await sincronizza();
}

/** Quanti eventi creati qui aspettano ancora di partire. */
export const nonInviati = (): number => (app.utente ? codaDi(app.utente.id).length : 0);

// --- Backup ---
/** Ripristina un backup. Serve la password; dopo, tutti i dispositivi devono accedere di nuovo. */
export async function ripristina(nome: string, password: string): Promise<void> {
  const utente = app.utente;
  if (!utente) return;
  const pre = await api.prelogin(utente.username);
  const { authKey } = await C.deriveKeys(password, C.b64.dec(pre.kdf_salt), pre.kdf);
  await api.ripristinaBackup(nome, authKey);
  await dimentica(); // i dati sul dispositivo appartengono allo stato di prima
}

/** Eliminare un account chiede di nuovo la password di chi lo fa. */
export async function eliminaPersona(id: string, password: string): Promise<void> {
  const utente = app.utente;
  if (!utente) return;
  const pre = await api.prelogin(utente.username);
  const { authKey } = await C.deriveKeys(password, C.b64.dec(pre.kdf_salt), pre.kdf);
  await api.eliminaPersona(id, authKey);
}

// --- Profilo cifrato ---
export interface Profilo { compleanno?: string; sezioni?: Sezione[] }
export async function leggiProfilo(): Promise<Profilo | null> {
  const u = app.utente;
  if (!u?.profile_blob) return {};
  if (!dek) return null;
  try { return await C.decryptJson<Profilo>(dek, u.profile_blob, `profile:${u.id}`); } catch { return null; }
}
export async function salvaProfilo(nome: { first_name?: string; last_name?: string }, profilo: Profilo | null): Promise<void> {
  const u = app.utente;
  if (!u) return;
  const blob = profilo && dek ? await C.encryptJson(dek, profilo, `profile:${u.id}`) : undefined;
  await api.salvaMe({ ...nome, profile_blob: blob });
  await dopoIlNome();
}
// --- Sezioni personali ---
/** Si riparte sempre dal profilo sul server, per non cancellare quello scritto da un altro dispositivo. */
async function cambiaSezioni(cambia: (lista: Sezione[]) => Sezione[]): Promise<void> {
  if (!dek) throw new Error(t('Sblocca gli eventi privati con la tua password.'));
  const u = await api.me();
  const chi = `profile:${u.id}`;
  // Se il profilo non si apre ci si ferma qui: riscriverlo lo perderebbe.
  const profilo = u.profile_blob ? await C.decryptJson<Profilo>(dek, u.profile_blob, chi) : {};
  await api.salvaMe({ profile_blob: await C.encryptJson(dek, { ...profilo, sezioni: cambia(profilo.sezioni ?? []) }, chi) });
  await sincronizza();
}
/** Crea o modifica una sezione personale e ne restituisce l'id. */
export async function salvaSezione(s: { id?: string | null; name: string; color: string }): Promise<string> {
  const id = s.id || nuovoId();
  await cambiaSezioni((l) => conSezione(l, { id, name: s.name, color: s.color }));
  return id;
}
/** Gli eventi restano, senza sezione. */
export const eliminaSezione = (id: string): Promise<void> => cambiaSezioni((l) => l.filter((s) => s.id !== id));

/** L'avviso sul nome cambiato si chiude subito; se il server non risponde ricompare alla prossima sincronizzazione. */
export async function avvisoNomeLetto(): Promise<void> {
  if (app.utente) app.utente.renamed_from = null;
  try { await api.avvisoNomeLetto(); } catch { /* si riproporrà */ }
}

export async function salvaNome(first_name: string, last_name: string): Promise<void> {
  await api.salvaMe({ first_name, last_name });
  await dopoIlNome();
}
/** Con un nome nuovo cambia anche ciò con cui si entra: lo sblocco sul dispositivo va aggiornato. */
async function dopoIlNome(): Promise<void> {
  await sincronizza();
  const salvato = leggi<Sblocco>(SBLOCCO);
  if (salvato && app.utente) scrivi(SBLOCCO, { ...salvato, username: app.utente.username });
}

/** Una notifica sola: letta o da rileggere. Il cambiamento si vede subito e torna indietro se il server rifiuta. */
export async function segnaNotifica(id: string, letta: boolean): Promise<void> {
  const n = app.inbox.items.find((x) => x.id === id);
  if (!n || n.read === letta) return;
  n.read = letta;
  app.inbox.unread += letta ? -1 : 1;
  try { await api.segnaNotifica(id, letta); } catch (e) { n.read = !letta; app.inbox.unread += letta ? 1 : -1; throw e; }
  await sincronizza();
}

export async function svuotaInbox(): Promise<void> {
  await api.svuotaInbox();
  await sincronizza();
}

/** Aprendo un evento le sue notizie risultano lette. Se il server non risponde le rimette la prossima lettura. */
export async function eventoVisto(evento: Evento): Promise<void> {
  const nuove = daLeggere(app.inbox.items, evento);
  if (!nuove.length || !app.online) return;
  for (const n of nuove) n.read = true;
  app.inbox.unread -= nuove.length;
  await api.eventoLetto(evento.id).catch(() => {});
}

/** La presa visione di un annuncio. Si vede subito e torna indietro se il server rifiuta. */
export async function presaVisione(id: string): Promise<void> {
  const a = app.inbox.announcements?.find((x) => x.id === id);
  if (!a || a.read) return;
  a.read = true;
  app.inbox.unread--;
  try { await api.annuncioVisto(id); } catch (e) { a.read = false; app.inbox.unread++; throw e; }
  await sincronizza();
}

export async function leggiTutto(): Promise<void> {
  await api.leggiTutto();
  await sincronizza();
}

/** La chat dei rappresentanti letta fino a `ultimo`: il conteggio nel menù si azzera subito. */
export async function chatLetta(gruppo: string, ultimo: number): Promise<void> {
  const c = app.inbox.chats?.find((x) => x.group_id === gruppo);
  if (c) { c.unread = 0; c.mentioned = false; }
  if (app.online) await api.chatLetta(gruppo, ultimo).catch(() => {});
}
