// Tema, modalità, lingua, disegno del grafico e filtri seguono la persona su tutti i suoi dispositivi.
import type { Scelte, StileGrafico } from './api';
import type { Filtri } from './events';

const ATTESA = 'th-scelte';

const GRAFICO = 'th-grafico';
/** Il disegno del grafico scelto su questo dispositivo; `null` se non è mai stato scelto. */
export function graficoScelto(): StileGrafico | null {
  try { const v = localStorage.getItem(GRAFICO); return v === 'linea' || v === 'blocchi' ? v : null; } catch { return null; }
}
export const ricordaGrafico = (s: StileGrafico): void => { try { localStorage.setItem(GRAFICO, s); } catch { /* storage non disponibile */ } };

const PROSSIMI = 'th-prossimi';
/** Se in home si vedono i giorni dopo oggi, come scelto su questo dispositivo; `null` se non è mai stato scelto. */
export function prossimiScelti(): boolean | null {
  try { const v = localStorage.getItem(PROSSIMI); return v === 'si' ? true : v === 'no' ? false : null; } catch { return null; }
}
export const ricordaProssimi = (v: boolean): void => { try { localStorage.setItem(PROSSIMI, v ? 'si' : 'no'); } catch { /* storage non disponibile */ } };

const SOTTO = 'th-eventi-sotto';
/** Se in home, sul computer, gli eventi stanno sotto la giornata invece che di lato; `null` se non è mai stato scelto. */
export function sottoScelto(): boolean | null {
  try { const v = localStorage.getItem(SOTTO); return v === 'si' ? true : v === 'no' ? false : null; } catch { return null; }
}
export const ricordaSotto = (v: boolean): void => { try { localStorage.setItem(SOTTO, v ? 'si' : 'no'); } catch { /* storage non disponibile */ } };

const FILTRI = 'th-filtri';
/** I filtri salvati su questo dispositivo, per ritrovarli subito anche senza rete; `null` se non ce ne sono. */
export function filtriScelti(): Filtri | null {
  try {
    const f = JSON.parse(localStorage.getItem(FILTRI) ?? 'null') as Filtri | null;
    return f && Array.isArray(f.tipi) && Array.isArray(f.materie) && ['tutti', 'pubblici', 'privati'].includes(f.visibilita) ? f : null;
  } catch { return null; }
}
export const ricordaFiltri = (f: Filtri): void => { try { localStorage.setItem(FILTRI, JSON.stringify(f)); } catch { /* storage non disponibile */ } };
/** I filtri sono dell'account: uscendo non restano sul dispositivo, né in attesa per chi entra dopo. */
export function scordaFiltri(): void {
  try { localStorage.removeItem(FILTRI); localStorage.removeItem(PROSSIMI); localStorage.removeItem(SOTTO); } catch { /* ignora */ }
  const { filters: _, upcoming: __, events_below: ___, ...resto } = inAttesa();
  salva(resto);
}

/** Le scelte fatte qui e non ancora arrivate al server. */
export function inAttesa(): Scelte {
  try { return JSON.parse(localStorage.getItem(ATTESA) ?? '{}') as Scelte; } catch { return {}; }
}
const salva = (s: Scelte) => {
  try { if (Object.keys(s).length) localStorage.setItem(ATTESA, JSON.stringify(s)); else localStorage.removeItem(ATTESA); } catch { /* ignora */ }
};
export const daInviare = (s: Scelte): void => salva({ ...inAttesa(), ...s });
/** Toglie dall'attesa ciò che il server ha ricevuto, se nel frattempo non è cambiato di nuovo. */
export const inviate = (s: Scelte): void =>
  salva(Object.fromEntries(Object.entries(inAttesa()).filter(([k, v]) => JSON.stringify(s[k as keyof Scelte]) !== JSON.stringify(v))));
export const scordaAttesa = (): void => salva({});

/**
 * Cosa vale su questo dispositivo e cosa va mandato al server. Vince ciò che è stato scelto qui e
 * non è ancora arrivato; poi il server. Quello che il server non ha lo si prende da chi ha scelto.
 */
export function concilia(server: Scelte, attesa: Scelte, scelteQui: Scelte): { valgono: Scelte; invia: Scelte } {
  const mancanti = Object.fromEntries(Object.entries(scelteQui).filter(([k]) => !(k in server)));
  const invia: Scelte = { ...mancanti, ...attesa };
  return { valgono: { ...server, ...invia }, invia };
}
