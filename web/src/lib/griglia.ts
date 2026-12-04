// La griglia a ore della vista settimana: dove sta ogni evento e quali ore si mostrano.
import { daSecondi } from './dates';

/** La scuola: si vedono sempre almeno queste ore. */
const DALLE = 8;
const ALLE = 18;
/** Anche un evento brevissimo occupa questo spazio, altrimenti non si legge. */
export const MINUTI_MINIMI = 45;

export const minutiDi = (d: Date): number => d.getHours() * 60 + d.getMinutes();

type Durata = { starts_at: number; ends_at: number | null };

/** In una pila ogni riga ha bisogno di almeno questi minuti di altezza: il titolo si legge e si tocca. */
const MINUTI_PER_RIGA = 26;
/** Quante righe può avere una pila: con più eventi l'ultima dice quanti ne restano. */
const IN_PILA = 3;

/** Gli eventi di una pila che si disegnano, e quanti restano fuori. */
export function inVista<E>(eventi: E[]): { mostrati: E[]; altri: number } {
  const mostrati = eventi.length > IN_PILA ? eventi.slice(0, IN_PILA - 1) : eventi;
  return { mostrati, altri: eventi.length - mostrati.length };
}

/**
 * Un riquadro dentro il suo giorno: minuti dalla mezzanotte, colonna tra quelli che si sovrappongono.
 * Gli eventi che iniziano alla stessa ora stanno nello stesso riquadro, uno sotto l'altro.
 */
export interface Blocco<E> { eventi: E[]; inizio: number; fine: number; colonna: number; colonne: number }

/**
 * Dispone gli eventi con un orario di un giorno. Senza ora di fine durano un'ora. I riquadri che si
 * sovrappongono si dividono la larghezza.
 */
export function blocchi<E extends Durata>(eventi: E[]): Blocco<E>[] {
  const pile = new Map<number, Blocco<E>>();
  for (const evento of eventi) {
    const inizio = minutiDi(daSecondi(evento.starts_at));
    const durata = evento.ends_at === null ? 60 : Math.round((evento.ends_at - evento.starts_at) / 60);
    const b = pile.get(inizio) ?? { eventi: [], inizio, fine: inizio, colonna: 0, colonne: 1 };
    b.eventi.push(evento);
    b.fine = Math.min(24 * 60, Math.max(b.fine, inizio + Math.max(durata, MINUTI_MINIMI, Math.min(b.eventi.length, IN_PILA) * MINUTI_PER_RIGA)));
    pile.set(inizio, b);
  }
  const ordinati = [...pile.values()].sort((a, b) => a.inizio - b.inizio);

  let gruppo: Blocco<E>[] = [];
  let finoA = 0;
  const chiudi = () => {
    const n = gruppo.reduce((m, b) => Math.max(m, b.colonna + 1), 1);
    for (const b of gruppo) b.colonne = n;
    gruppo = [];
  };
  for (const b of ordinati) {
    if (b.inizio >= finoA) chiudi();
    const occupate = new Set(gruppo.filter((a) => a.fine > b.inizio).map((a) => a.colonna));
    while (occupate.has(b.colonna)) b.colonna++;
    gruppo.push(b);
    finoA = Math.max(finoA, b.fine);
  }
  chiudi();
  return ordinati;
}

/** La prima e l'ultima ora della griglia: si allarga per far stare gli eventi e l'ora di adesso. */
export function oreVisibili(tutti: { inizio: number; fine: number }[], adesso?: number): { da: number; a: number } {
  const estremi = adesso === undefined ? tutti : [...tutti, { inizio: adesso, fine: adesso + 1 }];
  return {
    da: Math.min(DALLE, ...estremi.map((b) => Math.floor(b.inizio / 60))),
    a: Math.min(24, Math.max(ALLE, ...estremi.map((b) => Math.ceil(b.fine / 60)))),
  };
}
