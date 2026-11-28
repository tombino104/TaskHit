// La chiave dei dati ricordata su questo dispositivo, così la password si scrive solo per accedere.
// Sta in IndexedDB come CryptoKey non esportabile: l'app la usa ma non può leggerne i byte.
// Si cancella uscendo o quando la sessione finisce. Se il browser non lo permette, si chiede la password.
const DB = 'th-chiavi';
const TABELLA = 'chiavi';
const VOCE = 'dek';

interface Ricordata { utente: string; chiave: CryptoKey }

async function esegui<T>(modo: IDBTransactionMode, op: (s: IDBObjectStore) => IDBRequest<T>): Promise<T | undefined> {
  try {
    const db = await new Promise<IDBDatabase>((si, no) => {
      const r = indexedDB.open(DB, 1);
      r.onupgradeneeded = () => r.result.createObjectStore(TABELLA);
      r.onsuccess = () => si(r.result);
      r.onerror = () => no(r.error);
    });
    try {
      return await new Promise<T>((si, no) => {
        const t = db.transaction(TABELLA, modo);
        const r = op(t.objectStore(TABELLA));
        t.oncomplete = () => si(r.result);
        t.onabort = t.onerror = () => no(t.error);
      });
    } finally { db.close(); }
  } catch { return undefined; }
}

export async function ricordaChiave(utente: string, chiave: CryptoKey): Promise<boolean> {
  return (await esegui('readwrite', (s) => s.put({ utente, chiave } satisfies Ricordata, VOCE))) !== undefined;
}

/** La chiave, solo se è di questo utente. */
export async function chiaveRicordata(utente: string): Promise<CryptoKey | null> {
  const v = await esegui<Ricordata | undefined>('readonly', (s) => s.get(VOCE));
  return v?.utente === utente ? v.chiave : null;
}

export async function scordaChiave(): Promise<void> {
  await esegui('readwrite', (s) => s.delete(VOCE));
}
