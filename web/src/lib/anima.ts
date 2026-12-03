// Movimenti brevi e uguali in tutta l'app; chi ha chiesto di ridurre le animazioni non ne vede.
export const ridotte = (): boolean => matchMedia('(prefers-reduced-motion: reduce)').matches;
export const DURATA = 220;
const OPZIONI = { duration: DURATA, easing: 'cubic-bezier(.22, .61, .36, 1)' };

/** Il contenuto appena cambiato compare sfumando. */
export function sfuma(nodi: Iterable<Element>): void {
  if (ridotte()) return;
  for (const el of nodi) el.animate([{ opacity: .25 }, { opacity: 1 }], OPZIONI);
}

/** Il contenuto entra di lato: da destra andando avanti (1), da sinistra tornando indietro (-1). */
export function scivola(nodi: Iterable<Element>, verso: -1 | 1): void {
  if (ridotte()) return;
  for (const el of nodi) el.animate([{ translate: `${verso * 28}px 0` }, { translate: '0 0' }], OPZIONI);
}
