// Tema, modalità, lingua e disegno del grafico seguono la persona su tutti i suoi dispositivi.
import type { Scelte, StileGrafico } from './api';

const ATTESA = 'th-scelte';

const GRAFICO = 'th-grafico';
/** Il disegno del grafico scelto su questo dispositivo; `null` se non è mai stato scelto. */
export function graficoScelto(): StileGrafico | null {
  try { const v = localStorage.getItem(GRAFICO); return v === 'linea' || v === 'blocchi' ? v : null; } catch { return null; }
}
export const ricordaGrafico = (s: StileGrafico): void => { try { localStorage.setItem(GRAFICO, s); } catch { /* storage non disponibile */ } };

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
  salva(Object.fromEntries(Object.entries(inAttesa()).filter(([k, v]) => s[k as keyof Scelte] !== v)));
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
