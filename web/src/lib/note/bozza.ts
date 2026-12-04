// Quello che si sta scrivendo in una nota della classe, finché non è salvato: un ricaricamento o un tocco
// sbagliato non lo devono perdere. Le note private non passano di qui, perché qui non si cifra.
export interface Campi { titolo: string; corpo: string; /** Il gruppo; vuoto per una nota privata. */ dove: string; materia: string; cartella: string; percorso: string }

const PRIMA = 'th-bozza-nota:';

export const bozza = {
  leggi(chiave: string): Campi | null {
    try { const v = JSON.parse(localStorage.getItem(PRIMA + chiave) ?? 'null'); return typeof v?.corpo === 'string' && v.dove ? (v as Campi) : null; } catch { return null; }
  },
  scrivi(chiave: string, campi: Campi): void {
    if (chiave) try { localStorage.setItem(PRIMA + chiave, JSON.stringify(campi)); } catch { /* spazio esaurito */ }
  },
  togli(chiave: string): void {
    if (chiave) try { localStorage.removeItem(PRIMA + chiave); } catch { /* ignora */ }
  },
  /** Uscendo spariscono tutte quelle dell'utente. */
  scorda(utente: string): void {
    try { for (const k of Object.keys(localStorage)) if (k.startsWith(`${PRIMA}${utente}:`)) localStorage.removeItem(k); } catch { /* ignora */ }
  },
};
