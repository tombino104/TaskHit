// Gli eventi creati mentre il server non risponde: restano sul dispositivo e partono da soli.
//
// Ogni voce ha già il suo id: se una richiesta arriva due volte il server la riconosce e non crea doppioni.
// I privati si salvano già cifrati. La coda è divisa per utente e sopravvive a una sessione scaduta;
// si svuota solo uscendo apposta.
import { ApiError, type DatiPubblici } from './api';

const CHIAVE = 'th-coda';

interface Comune {
  id: string; utente: string; creato: number;
  /** Perché il server l'ha rifiutato: non si ritenta da solo. */
  errore?: string;
}
export type InCoda = Comune & (
  /** `serie`: le date di un evento ricorrente; per i privati sta dentro il contenuto cifrato. */
  | { privato: false; dati: DatiPubblici; nota?: string; publish_at?: number; serie?: string }
  /** `promemoria`: le ore degli avvisi, che il server deve conoscere senza leggere l'evento. */
  | { privato: true; payload: string; promemoria: number[] }
);

function tutte(): InCoda[] {
  try { const v = JSON.parse(localStorage.getItem(CHIAVE) ?? '[]'); return Array.isArray(v) ? v : []; } catch { return []; }
}
/** Falso se il dispositivo non riesce a salvare. */
function scrivi(voci: InCoda[]): boolean {
  try { localStorage.setItem(CHIAVE, JSON.stringify(voci)); } catch { return false; }
  void rispecchiaCoda();
  return true;
}

// --- Invio ad app chiusa ---
// Il service worker (public/sw-coda.js) non vede il localStorage: gli si tiene una copia in cache.
const CACHE = 'th-coda';
let copia: Promise<void> = Promise.resolve();

/** Aggiorna la copia per il service worker e, se c'è qualcosa da mandare, gli chiede di pensarci. */
export function rispecchiaCoda(): Promise<void> {
  copia = copia.then(async () => {
    if (!globalThis.caches) return;
    const voci = tutte();
    const c = await caches.open(CACHE);
    await c.put('/th-coda', new Response(JSON.stringify(voci), { headers: { 'content-type': 'application/json' } }));
    if (voci.some((v) => v.errore === undefined)) prenotaInvio();
  }).catch(() => { /* senza cache gli eventi partono all'apertura dell'app */ });
  return copia;
}

/** Il browser sa mandare gli eventi anche ad app chiusa (Android, Chrome, Edge; non iPhone). */
export const invioAdAppChiusa = (): boolean => 'SyncManager' in globalThis;

function prenotaInvio(): void {
  if (!invioAdAppChiusa()) return;
  // Non si aspetta: senza service worker `ready` non si risolve mai.
  void globalThis.navigator?.serviceWorker?.ready
    .then((r) => (r as ServiceWorkerRegistration & { sync: { register(tag: string): Promise<void> } }).sync.register('th-coda'))
    .catch(() => { /* rifiutato dal browser */ });
}
// La richiesta si consuma anche se il server era assente ad app aperta: la si rinnova lasciando l'app.
globalThis.document?.addEventListener('visibilitychange', () => { if (document.visibilityState === 'hidden') void rispecchiaCoda(); });

/** Toglie dalla coda quello che il service worker ha già mandato e restituisce quanti erano. */
export async function raccogliInviati(): Promise<number> {
  if (!globalThis.caches) return 0;
  try {
    await copia;
    const c = await caches.open(CACHE);
    const ids: unknown = await (await c.match('/th-inviati'))?.json();
    if (!Array.isArray(ids)) return 0;
    await c.delete('/th-inviati');
    const voci = tutte();
    const restano = voci.filter((v) => !ids.includes(v.id));
    if (restano.length < voci.length) scrivi(restano);
    return voci.length - restano.length;
  } catch { return 0; }
}

export const codaDi = (utente: string): InCoda[] => tutte().filter((v) => v.utente === utente);

/** Aggiunge una voce, o sostituisce quella con lo stesso id. */
export function accoda(voce: InCoda): boolean {
  const voci = tutte();
  const i = voci.findIndex((v) => v.id === voce.id);
  if (i < 0) voci.push(voce); else voci[i] = voce;
  return scrivi(voci);
}
export const togliDallaCoda = (id: string): void => { scrivi(tutte().filter((v) => v.id !== id)); };
export const svuotaCoda = (utente: string): void => { scrivi(tutte().filter((v) => v.utente !== utente)); };
export function segnaErrore(id: string, errore: string | undefined): void {
  scrivi(tutte().map((v) => (v.id === id ? { ...v, errore } : v)));
}

/** Errori che passano da soli: server assente o in difficoltà, sessione scaduta, troppe richieste. */
export const riprovabile = (e: unknown): boolean =>
  !(e instanceof ApiError) || e.status === 0 || e.status === 401 || e.status === 429 || e.status >= 500;

/**
 * Manda in ordine le voci di un utente e restituisce quante sono arrivate. Si ferma al primo errore
 * passeggero; quelle rifiutate restano in coda con il motivo. `valida` diventa falso se si esce intanto.
 */
export async function spedisciCoda(
  utente: string, invia: (v: InCoda) => Promise<unknown>, motivo: (e: unknown) => string, valida: () => boolean = () => true,
): Promise<number> {
  let arrivate = 0;
  for (const { id } of codaDi(utente)) {
    // Riletta ogni volta: nel frattempo può essere stata corretta o eliminata.
    const voce = codaDi(utente).find((v) => v.id === id);
    if (!voce || voce.errore !== undefined) continue;
    if (!valida()) break;
    try {
      await invia(voce);
      togliDallaCoda(id);
      arrivate++;
    } catch (e) {
      if (riprovabile(e)) break;
      segnaErrore(id, motivo(e));
    }
  }
  return arrivate;
}
