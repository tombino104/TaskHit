// Le note personali stanno sul dispositivo, cifrate, e si scrivono anche senza rete. Il server ne tiene
// una copia illeggibile: qui si decide come le due si rimettono in pari.
import { ApiError } from '../api';

export interface Personale {
  id: string;
  /** Il contenuto cifrato con la chiave dei dati. */
  payload: string;
  /** La revisione del server da cui parte; 0 se non c'è mai arrivata. */
  rev: number;
  /** Gli allegati che usa: il server non li può leggere nel testo cifrato. */
  allegati?: string[];
  /** Cambiata qui e non ancora mandata. */
  sporca: boolean;
  /** Eliminata qui: resta finché il server non lo sa. */
  eliminata: boolean;
  /** Perché il server l'ha rifiutata: non si ritenta finché non cambia. */
  errore?: string;
}
export interface DalServer { id: string; payload: string; rev: number }

/** Le note del dispositivo aggiornate con quelle del server. Ciò che è cambiato qui non si tocca. */
export function unisci(qui: Personale[], server: DalServer[]): Personale[] {
  const la = new Map(server.map((s) => [s.id, s]));
  const out: Personale[] = [];
  for (const n of qui) {
    const s = la.get(n.id);
    la.delete(n.id);
    if (n.sporca || n.eliminata) out.push(n);
    else if (s) out.push({ id: s.id, payload: s.payload, rev: s.rev, sporca: false, eliminata: false });
    // Sparita dal server dopo esserci stata: eliminata altrove.
    else if (n.rev === 0) out.push(n);
  }
  for (const s of la.values()) out.push({ id: s.id, payload: s.payload, rev: s.rev, sporca: false, eliminata: false });
  return out;
}

export interface Canale {
  salva(id: string, payload: string, rev: number, allegati: string[]): Promise<{ rev: number }>;
  elimina(id: string, rev: number): Promise<unknown>;
  elenco(): Promise<DalServer[]>;
  /** La stessa nota con un id nuovo, segnata come copia: serve quando due dispositivi l'hanno cambiata. */
  copia(n: Personale): Promise<Personale | null>;
}
export interface Magazzino {
  leggi(): Promise<Personale[]>;
  /** Cambia l'elenco senza che altre modifiche si infilino in mezzo. */
  cambia(f: (voci: Personale[]) => Personale[]): Promise<Personale[]>;
}

const conflitto = (e: unknown): boolean => e instanceof ApiError && e.status === 409;
const passeggero = (e: unknown): boolean => !(e instanceof ApiError) || e.status === 0 || e.status === 401 || e.status === 429 || e.status >= 500;

/** Manda al server ciò che è cambiato qui. Si ferma al primo errore passeggero. */
export async function spedisci(m: Magazzino, c: Canale, motivo: (e: unknown) => string): Promise<void> {
  for (const { id } of (await m.leggi()).filter((n) => n.sporca || n.eliminata)) {
    // Riletta ogni volta: nel frattempo può essere cambiata.
    const n = (await m.leggi()).find((x) => x.id === id);
    if (!n || n.errore !== undefined) continue;
    try {
      if (n.eliminata) {
        if (n.rev > 0) await c.elimina(id, n.rev);
        await m.cambia((v) => v.filter((x) => x.id !== id));
      } else {
        const { rev } = await c.salva(id, n.payload, n.rev, n.allegati ?? []);
        await m.cambia((v) => v.map((x) => (x.id === id ? { ...x, rev, sporca: x.payload !== n.payload } : x)));
      }
    } catch (e) {
      if (conflitto(e)) {
        const server = (await c.elenco()).find((s) => s.id === id);
        const adesso = (await m.leggi()).find((x) => x.id === id);
        // Cambiata anche altrove: vale quella del server, e quella scritta qui diventa una copia.
        const doppia = adesso && !adesso.eliminata ? await c.copia(adesso) : null;
        if (adesso && !adesso.eliminata && !doppia) return;
        await m.cambia((v) => [
          ...v.filter((x) => x.id !== id),
          ...(server ? [{ id, payload: server.payload, rev: server.rev, sporca: false, eliminata: false }] : []),
          ...(doppia ? [doppia] : []),
        ]);
      } else if (passeggero(e)) {
        return;
      } else {
        await m.cambia((v) => v.map((x) => (x.id === id ? { ...x, errore: motivo(e) } : x)));
      }
    }
  }
}

// --- IndexedDB ---
const DB = 'th-note';
const TABELLA = 'note';

function apri(): Promise<IDBDatabase> {
  return new Promise((si, no) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore(TABELLA);
    r.onsuccess = () => si(r.result);
    r.onerror = () => no(r.error);
  });
}

async function esegui<T>(modo: IDBTransactionMode, op: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const db = await apri();
  try {
    return await new Promise<T>((si, no) => {
      const t = db.transaction(TABELLA, modo);
      const r = op(t.objectStore(TABELLA));
      t.oncomplete = () => si(r.result);
      t.onabort = t.onerror = () => no(t.error);
    });
  } finally { db.close(); }
}

export const prendi = <T>(chiave: string): Promise<T | undefined> => esegui<T | undefined>('readonly', (s) => s.get(chiave)).catch(() => undefined);
export const metti = (chiave: string, valore: unknown): Promise<unknown> => esegui('readwrite', (s) => s.put(valore, chiave));
export const togli = (chiave: string): Promise<unknown> => esegui('readwrite', (s) => s.delete(chiave)).catch(() => undefined);
export const chiavi = (inizio: string): Promise<string[]> =>
  esegui<IDBValidKey[]>('readonly', (s) => s.getAllKeys(IDBKeyRange.bound(inizio, `${inizio}\uffff`))).then((k) => k.map(String), () => []);

/** Una modifica alla volta, anche se chiesta da punti diversi dell'app. */
let fila: Promise<unknown> = Promise.resolve();
function inFila<T>(op: () => Promise<T>): Promise<T> {
  const r = fila.then(op, op);
  fila = r.catch(() => {});
  return r;
}

export const magazzino = (utente: string): Magazzino => {
  const chiave = `personali:${utente}`;
  const leggi = async () => (await prendi<Personale[]>(chiave)) ?? [];
  return {
    leggi: () => inFila(leggi),
    cambia: (f) => inFila(async () => { const nuove = f(await leggi()); await metti(chiave, nuove); return nuove; }),
  };
};
