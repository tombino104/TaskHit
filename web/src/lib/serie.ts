// Eventi ricorrenti: da giorni della settimana e data finale alle singole date.
import { chiave, daChiave, indiceGiorno, piuGiorni } from './dates';

/** Le date al massimo di un evento ricorrente: il server ne accetta altrettante. */
export const MASSIMO_DATE = 60;

/**
 * I giorni fra `primo` e `ultimo` compresi che cadono in uno di quelli scelti (0 = lunedì).
 * Si ferma appena oltre il massimo, quanto basta per accorgersene.
 */
export function dateRicorrenti(primo: string, ultimo: string, giorni: number[]): string[] {
  const date: string[] = [];
  if (!primo || !ultimo || !giorni.length) return date;
  for (let d = daChiave(primo); chiave(d) <= ultimo && date.length <= MASSIMO_DATE; d = piuGiorni(d, 1)) {
    if (giorni.includes(indiceGiorno(d))) date.push(chiave(d));
  }
  return date;
}

/** Di quanti giorni di calendario si va da `a` a `b`. */
export const distanza = (a: string, b: string): number => Math.round((daChiave(b).getTime() - daChiave(a).getTime()) / 86_400_000);
