// Client HTTP minimo. Il cookie di sessione è HttpOnly: da qui non si legge e non serve.
import type { Filtri } from './events';
import { t } from './i18n';

export class ApiError extends Error {
  constructor(public status: number, message: string, public retryAfter?: number, public blocco?: Blocco) { super(message); }
}

/** Il server firma così gli eventi di chi è stato eliminato: è l'unico nome da tradurre. */
const CAMPI_NOME = ['name', 'display_name', 'actor', 'approver', 'approved_by'];
const tradotto = (campo: string, valore: unknown): unknown =>
  valore === 'Account eliminato' && CAMPI_NOME.includes(campo) ? t('Account eliminato') : valore;

/** Chi vuole sapere se il server risponde (lo stato dell'app) si registra qui. */
let rete: (raggiunto: boolean) => void = () => {};
export const ascoltaRete = (f: (raggiunto: boolean) => void): void => { rete = f; };

/** Risposte di chi sta davanti al server (proxy di Umbrel, tunnel Cloudflare) quando il server non c'è. */
const intermediario = (stato: number) => stato === 502 || stato === 504 || (stato >= 520 && stato <= 530);
/** Una lettura che non arriva entro questo tempo vale come server assente: si passa alla copia salvata. */
const ATTESA = 10_000;
/** Lo stesso per la creazione di un evento, che si può ripetere senza doppioni: poi resta in attesa sul dispositivo. */
const ATTESA_INVIO = 15_000;

function irraggiungibile(): never {
  rete(false);
  throw new ApiError(0, t('Server non raggiungibile.'));
}

/** `keepalive` fa partire la richiesta anche se la pagina si sta chiudendo; `attesa` la lascia perdere dopo un po'. */
async function chiedi(method: string, path: string, body: unknown, keepalive: boolean, attesa: number, extra?: Record<string, string>): Promise<{ res: Response; testo: string; data: any }> {
  let res: Response;
  let testo: string;
  try {
    res = await fetch(path, {
      method,
      credentials: 'same-origin',
      keepalive,
      signal: attesa ? AbortSignal.timeout?.(attesa) : undefined,
      headers: body === undefined ? extra : { ...extra, 'content-type': body instanceof Blob ? 'application/octet-stream' : 'application/json' },
      body: body === undefined || body instanceof Blob ? body : JSON.stringify(body),
    });
    testo = await res.text();
  } catch {
    irraggiungibile();
  }
  let data: any = null;
  try { data = JSON.parse(testo, tradotto); } catch { /* risposta vuota o pagina di errore */ }
  // Un errore di TaskHit è sempre JSON con `error`; e una risposta buona non è mai una pagina HTML.
  if (intermediario(res.status) || (res.status >= 500 && typeof data?.error !== 'string') || (res.ok && data === null && testo)) irraggiungibile();
  rete(true);
  if (!res.ok) {
    const retry = Number(res.headers.get('retry-after')) || undefined;
    throw new ApiError(res.status, data?.error ?? t('Errore {n}', { n: res.status }), retry, data?.blocked);
  }
  return { res, testo, data };
}

async function call<T>(method: string, path: string, body?: unknown, keepalive = false, attesa = method === 'GET' ? ATTESA : 0): Promise<T> {
  return ((await chiedi(method, path, body, keepalive, attesa)).data ?? {}) as T;
}

/** Un allegato: byte, non testo. */
async function scaricaFile(id: string): Promise<ArrayBuffer> {
  let res: Response;
  let dati: ArrayBuffer;
  try {
    res = await fetch(`/api/files/${id}`, { credentials: 'same-origin' });
    dati = await res.arrayBuffer();
  } catch {
    irraggiungibile();
  }
  if (intermediario(res.status)) irraggiungibile();
  rete(true);
  if (!res.ok) throw new ApiError(res.status, res.status === 404 ? t('Il file non c’è più.') : t('Errore {n}', { n: res.status }));
  return dati;
}

// --- Solo ciò che è cambiato ---
/** L'ultima risposta di una lettura, con il segno che il server le ha dato. */
interface Vista { versione: string; testo: string }
const viste = new Map<string, Vista>();
/** Il segno di ogni risposta consegnata, per salvarlo accanto alla copia che ne contiene i dati. */
const segni = new WeakMap<object, string>();
export const versioneDi = (dato: unknown): string | undefined => (typeof dato === 'object' && dato ? segni.get(dato) : undefined);
/** All'avvio: la copia sul dispositivo vale come ultima risposta, così non si riscarica ciò che c'è già. */
export function riprendiVista(path: string, versione: string | undefined, dato: unknown): void {
  if (versione && dato && !viste.has(path)) viste.set(path, { versione, testo: JSON.stringify(dato) });
}
export const scordaViste = (): void => viste.clear();

/** Gli eventi cambiati e quelli spariti, applicati alla lista di prima, nell'ordine del server. */
export function applicaDifferenze(prima: EventoServer[], cambiati: EventoServer[], tolti: string[]): EventoServer[] {
  const per = new Map(prima.map((e) => [e.id, e]));
  for (const id of tolti) per.delete(id);
  for (const e of cambiati) per.set(e.id, e);
  const quando = (e: EventoServer) => e.data?.starts_at ?? -Infinity;
  return [...per.values()].sort((a, b) => (quando(a) === quando(b) ? a.created_at - b.created_at : quando(a) < quando(b) ? -1 : 1));
}

/** Una lettura che il server manda solo se è cambiata (o, per gli eventi, solo per le parti cambiate). */
async function letta<T>(path: string): Promise<T> {
  const prima = viste.get(path);
  const { res, testo, data } = await chiedi('GET', path, undefined, false, ATTESA, { 'x-versione': prima?.versione ?? '' });
  let intero = testo;
  if (prima && res.status === 204) intero = prima.testo;
  else if (prima && Array.isArray(data?.changed)) {
    const nuovi = JSON.parse(testo) as { changed: EventoServer[]; removed: string[] };
    intero = JSON.stringify({ events: applicaDifferenze(JSON.parse(prima.testo).events, nuovi.changed, nuovi.removed) });
  }
  const dato = (intero === testo ? (data ?? {}) : JSON.parse(intero, tradotto)) as T;
  const versione = res.headers.get('x-versione');
  if (versione) {
    viste.set(path, { versione, testo: intero });
    segni.set(dato as object, versione);
  } else viste.delete(path);
  return dato;
}

export type Ruolo = 'admin' | 'rappresentante' | 'nerd' | 'alunno';
export interface User { id: string; username: string; display_name: string; role: Ruolo }
export interface Me extends User {
  /** Manca nelle copie salvate sul dispositivo prima della 0.16. */
  settings?: Scelte;
  profile_blob: string | null; sessions: number;
  /** Vuoti per gli account creati prima di nome e cognome. */
  first_name: string | null; last_name: string | null;
  photo: number | null;
  rename_request: { reason: string; tags: string[] } | null;
  /** Il nome di prima, se qualcun altro l'ha corretto e l'avviso non è ancora stato letto. */
  renamed_from?: string | null;
  /** Falso finché la chiave di recupero non può reimpostare la password (account nati prima della 0.9). */
  recovery_ready?: boolean;
}
export interface Blocco { kind: 'sospeso' | 'espulso'; until: number | null; reason: string; tags: string[] }
export type Azione = 'sospendi' | 'espelli' | 'nome' | 'annulla_nome' | 'foto' | 'riattiva';
export interface Moderato { id: string; name: string; role: Ruolo; class_ids: string[]; photo: number | null; block: Blocco | null; renaming: boolean; can_moderate: boolean }
/** Un rappresentante che espelle ha bisogno del sì degli altri rappresentanti della classe. */
export interface RichiestaEspulsione {
  id: string; user_id: string; name: string; by: string; reason: string; tags: string[];
  approvals: number; needed: number; mine: boolean; can_approve: boolean; approved: boolean;
}
export interface Kdf { alg: string; m_kib: number; t: number; p: number; len: number }
export interface SetupStatus { needs_setup: boolean; kdf: Kdf }
export interface LoginResult { user: User; kdf_salt: string; wrapped_key: string }
export interface ThemeColors {
  sfondo: string; superficie: string; inchiostro: string; inchiostro2: string;
  attenuato: string; filetto: string; accento: string; suAccento: string;
  /** Il pastello degli annunci da vedere; facoltativo. */
  nuovo?: string;
  /** I corsi nel grafico; facoltativo. */
  corsi?: string;
}
export interface Theme {
  id: string; nome: string;
  chiaro: ThemeColors; scuro: ThemeColors; font?: { titoli?: string; testo?: string; dati?: string };
}
export interface NuovoAccount {
  first_name: string; last_name: string; auth_key: string; kdf_salt: string;
  wrapped_key: string; recovery_wrapped_key?: string; recovery_proof?: string;
}

export interface NuovaPassword {
  username: string; code: string; auth_key: string; kdf_salt: string;
  wrapped_key: string; recovery_wrapped_key: string; recovery_proof: string;
}

/** `mia`: una sezione personale, aggiunta sul dispositivo; il server non la conosce. */
export interface Materia { id: string; name: string; color: string; mia?: boolean }
export interface Tipo {
  id: string; name: string; subs: string[]; personal: boolean;
  /** Tipi ritirati: servono solo a leggere gli eventi vecchi. */
  hidden: boolean;
  /** Giorni interi in cui non si mettono verifiche: vacanze, ponti, stage. */
  days_off: boolean;
  /** Se i suoi eventi pesano nel grafico. Manca nelle copie salvate prima della 0.26. */
  in_chart?: boolean;
}
export interface Membro { id: string; name: string; role: Ruolo; photo: number | null }
export interface Gruppo {
  id: string; name: string; kind: 'classe' | 'gruppo'; mine: boolean; members: Membro[];
  /** Classe in cui è nato il gruppo. */
  parent_id: string | null;
  /** Se l'utente ne gestisce inviti e richieste (admin e rappresentanti). */
  manage: boolean;
  /** Solo per i gruppi di lavoro. */
  work: Lavoro | null;
}
export interface Lavoro {
  activity: string; leader_id: string | null; created_at: number; expires_at: number; max_expires_at: number; deletes_at: number;
  closed: boolean; representative: boolean; can_manage: boolean;
}
export interface NuoviGruppi { class_id: string; activity: string; days: number; groups: { name: string; member_ids: string[]; leader_id: string }[] }
export interface RigaOrario { label: string; time: string; cells: string[] }
export interface Orario { rows: RigaOrario[]; updated_at: number | null; can_edit: boolean }
export interface Impostazioni { instance_name: string; public_url: string; school_year: string; timezone: string }
export type IdPlugin = 'grafico' | 'turni';
/** `classes` sono le proprie classi che lo hanno acceso; manca nelle copie salvate prima della 0.24. */
export interface StatoPlugin { instance: boolean; user: boolean; classes?: string[] }
/** Il posto di un'interrogazione nel suo giro di turni. */
export interface Turni {
  round_id: string; seats: number; closes_at: number | null; booked: { id: string; name: string; photo: number | null }[];
  /** La data del giro in cui si è prenotati. */
  mine: string | null;
  dates: { event_id: string; starts_at: number; seats: number; taken: number }[];
  can_manage: boolean; missing: { id: string; name: string }[];
}
export interface NuoviTurni {
  group_id: string; title: string; description: string | null; tag_id: string | null; label_id: string | null;
  closes_at?: number; dates: { starts_at: number; seats: number }[];
}
export interface Meta {
  tags: Materia[]; labels: Tipo[]; groups: Gruppo[]; settings: Impostazioni;
  plugins: Record<IdPlugin, StatoPlugin>;
  /** Richieste di iscrizione che l'utente può accettare. */
  pending: number;
}

/** Campi di un evento: in chiaro se pubblico, dentro il blob cifrato se privato. */
export interface Campi {
  title: string; description: string | null; tag_id: string | null; label_id: string | null; sub_kind: string | null;
  starts_at: number; ends_at: number | null; alerts: string[];
}
export interface DatiPubblici extends Campi { group_id: string; subject_id: string | null }
export interface EventoServer {
  id: string; visibility: 'public' | 'private'; owner_id: string; rev: number; created_at: number; updated_at: number;
  created_by: { id: string; name: string; role: Ruolo }; updated_by: { name: string; role: Ruolo };
  approved_by: string | null; proposed: boolean; payload: string | null; data: DatiPubblici | null;
  /** La serie di un evento ricorrente pubblico. Manca nelle copie salvate prima della 0.26. */
  series_id?: string | null;
  /** Quando sarà pubblicato un evento programmato. Manca nelle copie salvate prima della 0.18. */
  publish_at?: number | null;
  /** Solo per le interrogazioni a turno. */
  turns?: Turni;
}
export type Modifiche = Partial<Record<keyof DatiPubblici, [unknown, unknown]>>;
export interface VoceStoria { at: number; kind: 'added' | 'modified' | 'deleted'; changes: Modifiche | null; actor: string | null; approver: string | null }
export type EsitoScrittura = 'published' | 'proposed' | 'saved' | 'scheduled';

export type Fotografia = Pick<DatiPubblici, 'title' | 'tag_id' | 'label_id' | 'sub_kind' | 'group_id' | 'starts_at'>
  /** Assente nelle notifiche salvate prima della 0.8. */
  & { subject_id?: string | null };
export type TipoProposta = 'create' | 'update' | 'delete';
export type AzioneNota = 'review' | 'published' | 'updated' | 'approved' | 'changes' | 'deleted' | 'link' | 'linked' | 'refused';
export interface Notifica {
  id: string; kind: 'added' | 'modified' | 'deleted' | 'proposal' | 'decision' | 'note'; event_id: string | null; at: number; read: boolean;
  actor: string | null;
  payload: { event: Fotografia & { id?: string }; /** Quante date, quando la notizia apre un giro di turni. */ turns?: number; changes?: Modifiche | null; approver?: string | null; proposal_kind?: TipoProposta; outcome?: 'approved' | 'rejected';
    /** Solo per le notizie sulle note. Quelle sui collegamenti hanno in `event` solo id e titolo dell’evento. */
    note?: { id: string; group_id: string; title: string }; action?: AzioneNota; comment?: string | null };
}
export interface Annuncio {
  id: string; group_id: string; text: string; important: boolean; at: number; author: string; read: boolean;
  mentions: Membro[]; can_delete: boolean;
}
export interface NuovoAnnuncio { group_id: string; text: string; important: boolean; mentions: string[] }
/** `announcements` manca nelle copie salvate sul dispositivo prima della 0.15. */
export interface Inbox { items: Notifica[]; unread: number; to_approve: number; announcements?: Annuncio[] }
export interface Proposta {
  id: string; kind: TipoProposta; event_id: string | null; note: string | null; created_at: number;
  proposer: { id: string; name: string; role: Ruolo }; data: DatiPubblici; current: DatiPubblici | null; can_decide: boolean; stale: boolean;
}

export interface Persona { id: string; username: string; display_name: string; first_name: string | null; last_name: string | null; role: Ruolo; disabled: boolean; group_ids: string[] }
export interface InAttesa { id: string; username: string; display_name: string; group_id: string | null; created_at: number }
export interface Invito { id: string; code: string; group_id: string; expires_at: number; uses: number }
export interface StatoAdmin {
  encrypted_at_rest: boolean; login_attempts_per_minute: number; remote_setup_blocked: boolean;
  origin_pinned: boolean;
}

export interface ImpostazioniBackup { enabled: boolean; /** 1 = lunedì … 7 = domenica */ days: number[]; time: string; keep: number }
export interface Backup {
  name: string; kind: 'auto' | 'manuale' | 'caricato' | 'sicurezza'; created_at: number; size: number;
  /** Allegati che il backup richiama senza contenerli: stanno sul server, una volta sola. */
  attachments: number; attachments_size: number;
}
/** `missing`: allegati che il backup richiama e che non si sono trovati. */
export interface Ripristinato { ok: boolean; missing: number }
export interface StatoBackup {
  settings: ImpostazioniBackup; timezone: string; next: number | null; error: string | null;
  copy: { active: boolean; latest_copied: boolean }; items: Backup[]; dir: string;
}

export interface DescrizioneDispositivo {
  kind: 'telefono' | 'tablet' | 'computer'; system: 'iphone' | 'ipad' | 'android' | 'mac' | 'windows' | 'chromeos' | 'linux' | 'altro';
  model: string; browser: string; installed: boolean;
}
export interface Dispositivo {
  id: string; current: boolean; created_at: number; last_seen: number; user_agent: string | null; device: DescrizioneDispositivo | null; notifications: boolean;
}
/** Le impostazioni che seguono la persona su tutti i dispositivi. */
export type StileGrafico = 'linea' | 'blocchi';
export interface Scelte { theme?: string; mode?: 'chiaro' | 'scuro' | 'sistema' | 'orari'; language?: string; chart?: StileGrafico; filters?: Filtri; /** La versione di cui si sono già lette le novità. */ news?: string }

export interface PreferenzePush { added: boolean; changed: boolean; reminders: boolean; proposals: boolean; announcements: boolean; quiet: boolean }
export interface StatoPush { key: string; endpoint: string | null; wanted: boolean; prefs: PreferenzePush }

type Ok = { ok: boolean };
const id = encodeURIComponent;

export interface BozzaNota { title: string; body: string; tag_id: string | null; folder_id: string | null }
/** Una nota della classe. `draft` è la versione in attesa: la vedono l'autore e chi approva. */
export interface NotaClasse extends BozzaNota {
  id: string; group_id: string; author_id: string; author: string; published: boolean;
  draft: (BozzaNota & { status: 'pending' | 'changes'; comment: string | null }) | null;
  rev: number; created_at: number; updated_at: number; updated_by: string | null;
  can_edit: boolean; can_review: boolean; can_delete: boolean;
}
export interface CartellaNote { id: string; group_id: string; tag_id: string | null; parent_id: string | null; name: string }
/** Appunti collegati a un evento: una nota, una cartella o la cartella di una materia. */
export interface Collegamento {
  id: string; event_id: string; group_id: string; note_id: string | null; folder_id: string | null; tag_id: string | null;
  /** Chiesto da chi non può collegare: aspetta una decisione. */
  pending: boolean; requester: string | null; event_title: string; event_starts_at: number; can_decide: boolean; can_delete: boolean;
}
export type Collegato = { note_id: string } | { folder_id: string } | { tag_id: string; group_id: string };
export interface NoteClasse { notes: NotaClasse[]; folders: CartellaNote[]; links: Collegamento[] }

export const api = {
  note: () => letta<NoteClasse>('/api/notes'),
  creaNota: (n: BozzaNota & { group_id: string }) => call<{ id: string; published: boolean }>('POST', '/api/notes', n),
  salvaNota: (id: string, n: BozzaNota & { rev: number }) => call<{ published: boolean }>('PUT', `/api/notes/${id}`, n),
  decidiNota: (id: string, rev: number, approve: boolean, comment?: string) => call('POST', `/api/notes/${id}/review`, { rev, approve, comment }),
  eliminaNota: (id: string) => call('POST', `/api/notes/${id}/delete`, {}),
  notaLetta: (id: string) => call('POST', `/api/inbox/notes/${id}/read`, {}),
  creaCartellaNote: (c: { group_id: string; tag_id: string | null; parent_id: string | null; name: string }) => call<{ id: string }>('POST', '/api/note-folders', c),
  rinominaCartellaNote: (id: string, name: string) => call('PUT', `/api/note-folders/${id}`, { name }),
  eliminaCartellaNote: (id: string) => call('POST', `/api/note-folders/${id}/delete`, {}),
  notePersonali: () => call<{ notes: { id: string; payload: string; rev: number }[] }>('GET', '/api/personal-notes'),
  salvaNotaPersonale: (id: string, payload: string, rev: number, files: string[]) => call<{ rev: number }>('PUT', `/api/personal-notes/${id}`, { payload, rev, files }, false, 15_000),
  /** Senza gruppo è un file di una nota personale, già cifrato. */
  caricaFile: (id: string, dati: Blob, gruppo?: string) => call<Ok>('PUT', `/api/files/${id}${gruppo ? `?group_id=${encodeURIComponent(gruppo)}` : ''}`, dati),
  scaricaFile,
  collegaAppunti: (event_id: string, cosa: Collegato) => call<{ id: string; pending: boolean }>('POST', '/api/note-links', { event_id, ...cosa }),
  decidiCollegamento: (id: string, approve: boolean) => call('POST', `/api/note-links/${id}/decide`, { approve }),
  togliCollegamento: (id: string) => call('POST', `/api/note-links/${id}/delete`, {}),
  eliminaNotaPersonale: (id: string, rev: number) => call('POST', `/api/personal-notes/${id}/delete`, { rev }),

  setupStatus: () => call<SetupStatus>('GET', '/api/setup/status'),
  setup: (b: NuovoAccount) => call<{ user: User }>('POST', '/api/setup', b),
  join: (b: NuovoAccount & { code: string }) => call<Ok>('POST', '/api/join', b),
  prelogin: (username: string) => call<{ kdf_salt: string; kdf: Kdf }>('POST', '/api/auth/prelogin', { username }),
  login: (username: string, auth_key: string) => call<LoginResult>('POST', '/api/auth/login', { username, auth_key }),
  logout: () => call<unknown>('POST', '/api/auth/logout', {}),
  mieChiavi: (auth_key: string) => call<{ wrapped_key: string }>('POST', '/api/me/keys', { auth_key }),
  cambiaPassword: (b: { auth_key: string; new_auth_key: string; kdf_salt: string; wrapped_key: string; recovery_proof: string }) => call<Ok>('POST', '/api/me/password', b),
  salvaRecupero: (b: { auth_key: string; recovery_proof: string; recovery_wrapped_key?: string }) => call<Ok>('POST', '/api/me/recovery', b),
  avviaRecupero: (username: string) => call<{ recovery_wrapped_key: string }>('POST', '/api/auth/recover/start', { username }),
  recupera: (b: { username: string; recovery_proof: string; auth_key: string; kdf_salt: string; wrapped_key: string }) => call<Ok>('POST', '/api/auth/recover', b),
  reimposta: (b: NuovaPassword) => call<Ok>('POST', '/api/auth/reset', b),
  codicePassword: (userId: string) => call<{ code: string; expires_at: number }>('POST', `/api/users/${id(userId)}/reset-code`, {}),
  me: () => letta<Me>('/api/me'),
  avvisoNomeLetto: () => call<Ok>('POST', '/api/me/name-notice', {}),
  salvaMe: (b: { first_name?: string; last_name?: string; profile_blob?: string }) => call<Ok>('PATCH', '/api/me', b),
  salvaFoto: (data: string) => call<Ok>('PUT', '/api/me/photo', { data }),
  togliFoto: () => call<Ok>('POST', '/api/me/photo/delete', {}),
  moderazione: () => call<{ users: Moderato[]; requests: RichiestaEspulsione[] }>('GET', '/api/moderation'),
  decidiEspulsione: (richiesta: string, approve: boolean) => call<{ ok: boolean; expelled: boolean }>('POST', `/api/moderation/requests/${id(richiesta)}/decide`, { approve }),
  sanziona: (userId: string, b: { action: Azione; tags?: string[]; reason?: string; days?: number }) => call<{ ok: boolean; pending: boolean }>('POST', `/api/users/${id(userId)}/sanction`, b),
  dispositivi: () => call<{ devices: Dispositivo[] }>('GET', '/api/me/sessions'),
  /** Senza `id` disconnette tutti gli altri. */
  disconnetti: (auth_key: string, deviceId?: string) => call<Ok>('POST', '/api/me/sessions/revoke', { auth_key, id: deviceId }),
  descriviDispositivo: (b: DescrizioneDispositivo) => call<Ok>('PUT', '/api/me/device', b),
  salvaScelte: (b: Scelte) => call<Ok>('PUT', '/api/me/settings', b),
  themes: () => call<{ themes: Theme[]; invalid: { file: string; error: string }[] }>('GET', '/api/themes'),

  meta: () => letta<Meta>('/api/meta'),
  creaMateria: (name: string, color: string) => call<{ id: string }>('POST', '/api/tags', { name, color }),
  creaTipo: (name: string, days_off?: boolean, in_chart?: boolean) => call<{ id: string }>('POST', '/api/labels', { name, days_off, in_chart }),
  salvaMateria: (tagId: string, name: string, color: string) => call<Ok>('PATCH', `/api/tags/${id(tagId)}`, { name, color }),
  eliminaMateria: (tagId: string) => call<Ok>('DELETE', `/api/tags/${id(tagId)}`),
  salvaTipo: (labelId: string, name: string, days_off?: boolean, in_chart?: boolean) => call<Ok>('PATCH', `/api/labels/${id(labelId)}`, { name, days_off, in_chart }),
  eliminaTipo: (labelId: string) => call<Ok>('DELETE', `/api/labels/${id(labelId)}`),
  salvaImpostazioni: (b: Partial<Impostazioni>) => call<Ok>('PUT', '/api/settings', b),
  salvaPlugin: (plugin: IdPlugin, scope: 'user' | 'class' | 'instance', enabled: boolean, group_id?: string) => call<Ok>('PUT', `/api/plugins/${id(plugin)}`, { scope, enabled, group_id }),
  creaTurni: (b: NuoviTurni) => call<{ event_ids: string[] }>('POST', '/api/turns', b),
  prenotaTurno: (eventId: string) => call<Ok>('POST', `/api/turns/events/${id(eventId)}/book`, {}),
  lasciaTurno: (eventId: string) => call<Ok>('POST', `/api/turns/events/${id(eventId)}/leave`, {}),
  assegnaTurno: (eventId: string, user_id: string, assigned: boolean) => call<Ok>('POST', `/api/turns/events/${id(eventId)}/assign`, { user_id, assigned }),
  sorteggiaTurni: (round: string) => call<{ drawn: number; left: number }>('POST', `/api/turns/${id(round)}/draw`, {}),
  statoAdmin: () => call<StatoAdmin>('GET', '/api/admin/status'),

  backup: () => call<StatoBackup>('GET', '/api/backups'),
  backupAdesso: () => call<Backup>('POST', '/api/backups', {}),
  salvaBackup: (b: ImpostazioniBackup) => call<Ok>('PUT', '/api/backups/settings', b),
  scaricaBackup: (name: string, soloDati = false) => `/api/backups/${id(name)}${soloDati ? '?solo_dati=true' : ''}`,
  eliminaBackup: (name: string) => call<Ok>('POST', `/api/backups/${id(name)}/delete`, {}),
  ripristinaBackup: (name: string, auth_key: string) => call<Ripristinato>('POST', `/api/backups/${id(name)}/restore`, { auth_key }),
  caricaBackup: (file: Blob) => call<Backup>('POST', '/api/backups/upload', file),
  ripristinaAlPrimoAvvio: (file: Blob) => call<Ripristinato>('POST', '/api/setup/restore', file),

  eventi: () => letta<{ events: EventoServer[] }>('/api/events'),
  creaPubblico: (eventId: string, data: DatiPubblici, note?: string, publish_at?: number, series?: string) =>
    call<{ status: EsitoScrittura; id: string }>('POST', '/api/events', { visibility: 'public', id: eventId, data, note, publish_at, series }, false, ATTESA_INVIO),
  creaPrivato: (eventId: string, payload: string) =>
    call<{ status: EsitoScrittura; id: string }>('POST', '/api/events', { visibility: 'private', id: eventId, payload }, false, ATTESA_INVIO),
  /** `publish_at` vale solo per un evento programmato: una nuova ora, oppure 0 per pubblicarlo subito. */
  /** `following`: le date successive di un evento ricorrente a cui portare le stesse modifiche. */
  modifica: (eventId: string, b: { rev: number; data?: DatiPubblici; payload?: string; note?: string; publish_at?: number; following?: { id: string; rev: number; starts_at: number; ends_at: number | null }[] }) =>
    call<{ status: EsitoScrittura }>('PUT', `/api/events/${id(eventId)}`, b),
  elimina: (eventId: string, rev: number, note?: string, following?: boolean) =>
    call<{ status: EsitoScrittura }>('POST', `/api/events/${id(eventId)}/delete`, { rev, note, following }),
  storia: (eventId: string) => call<{ history: VoceStoria[] }>('GET', `/api/events/${id(eventId)}/history`),

  statoPush: () => call<StatoPush>('GET', '/api/push'),
  iscriviPush: (b: { endpoint: string; p256dh: string; auth: string; lang: string }) => call<Ok>('PUT', '/api/push/subscription', b),
  disiscriviPush: () => call<Ok>('POST', '/api/push/subscription/delete', {}),
  preferenzePush: (b: PreferenzePush) => call<Ok>('PUT', '/api/push/prefs', b),
  provaPush: () => call<Ok>('POST', '/api/push/test', {}),
  promemoria: (eventId: string, times: number[]) => call<Ok>('PUT', `/api/events/${id(eventId)}/reminders`, { times }),

  orario: () => letta<Orario>('/api/timetable'),
  salvaOrario: (rows: RigaOrario[]) => call<Ok>('PUT', '/api/timetable', { rows }),
  inbox: () => letta<Inbox>('/api/inbox'),
  pubblicaAnnuncio: (b: NuovoAnnuncio) => call<{ id: string }>('POST', '/api/announcements', b),
  eliminaAnnuncio: (announcementId: string) => call<Ok>('POST', `/api/announcements/${id(announcementId)}/delete`, {}),
  leggiTutto: () => call<Ok>('POST', '/api/inbox/read', {}),
  svuotaInbox: () => call<Ok>('POST', '/api/inbox/clear', {}),
  eventoLetto: (eventId: string) => call<Ok>('POST', `/api/inbox/events/${id(eventId)}/read`, {}),
  annuncioVisto: (announcementId: string) => call<Ok>('POST', `/api/announcements/${id(announcementId)}/seen`, {}),
  segnaNotifica: (id: string, read: boolean) => call<Ok>('POST', `/api/inbox/${id}/read`, { read }),
  proposte: () => call<{ proposals: Proposta[] }>('GET', '/api/proposals'),
  decidi: (proposalId: string, approve: boolean) => call<Ok>('POST', `/api/proposals/${id(proposalId)}/decide`, { approve }, true),

  persone: () => call<{ users: Persona[]; pending: InAttesa[] }>('GET', '/api/users'),
  salvaPersona: (userId: string, b: { role?: Ruolo; disabled?: boolean; group_ids?: string[]; first_name?: string; last_name?: string }) => call<Ok>('PATCH', `/api/users/${id(userId)}`, b),
  accetta: (userId: string) => call<Ok>('POST', `/api/users/${id(userId)}/accept`, {}),
  rifiuta: (userId: string) => call<Ok>('POST', `/api/users/${id(userId)}/reject`, {}),
  eliminaPersona: (userId: string, auth_key: string) => call<Ok>('POST', `/api/users/${id(userId)}/delete`, { auth_key }),
  creaGruppo: (name: string, kind: Gruppo['kind'], parent_id?: string) => call<{ id: string }>('POST', '/api/groups', { name, kind, parent_id }),
  rinominaGruppo: (groupId: string, name: string) => call<Ok>('PATCH', `/api/groups/${id(groupId)}`, { name }),
  perditeGruppo: (groupId: string) => call<{ events: number; groups: number }>('GET', `/api/groups/${id(groupId)}/impact`),
  cancellaGruppo: (groupId: string) => call<Ok>('DELETE', `/api/groups/${id(groupId)}`),
  salvaMembri: (groupId: string, user_ids: string[]) => call<Ok>('PUT', `/api/groups/${id(groupId)}/members`, { user_ids }),
  creaGruppiLavoro: (b: NuoviGruppi) => call<{ ids: string[] }>('POST', '/api/work-groups', b),
  salvaGruppoLavoro: (groupId: string, member_ids: string[], leader_id: string) => call<Ok>('PUT', `/api/work-groups/${id(groupId)}`, { member_ids, leader_id }),
  prorogaGruppo: (groupId: string, days: number) => call<Ok>('POST', `/api/work-groups/${id(groupId)}/extend`, { days }),
  chiudiGruppo: (groupId: string) => call<Ok>('POST', `/api/work-groups/${id(groupId)}/close`, {}),
  eliminaGruppo: (groupId: string) => call<Ok>('POST', `/api/work-groups/${id(groupId)}/delete`, {}),
  inviti: () => call<{ invites: Invito[] }>('GET', '/api/invites'),
  creaInvito: (group_id: string) => call<{ code: string }>('POST', '/api/invites', { group_id }),
  revocaInvito: (inviteId: string) => call<Ok>('POST', `/api/invites/${id(inviteId)}/revoke`, {}),
};
