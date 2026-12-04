// Le curve del grafico. Passano per un punto in mezzo a ogni colonna (in orizzontale una colonna vale 1);
// fra due punti le tangenti sono orizzontali, così non scendono mai sotto lo zero né si incrociano.
const y = (n: number, unita: number, altezza: number) => +(altezza - n * unita).toFixed(2);

/** I tratti da un punto al successivo, nell'ordine dato. */
const tratti = (punti: [number, number][]) => punti.slice(1).map(([x, v], i) => {
  const [da, prima] = punti[i]!, meta = (da + x) / 2;
  return ` C${meta} ${prima} ${meta} ${v} ${x} ${v}`;
}).join('');

const punti = (valori: number[], unita: number, altezza: number): [number, number][] => valori.map((n, i) => [i + 0.5, y(n, unita, altezza)]);

export function curva(valori: number[], unita: number, altezza: number): string {
  const p = punti(valori, unita, altezza);
  return p.length ? `M${p[0]![0]} ${p[0]![1]}${tratti(p)}` : '';
}

/** La superficie colorata fra due curve: `sopra` non è mai sotto `sotto`. */
export function fascia(sotto: number[], sopra: number[], unita: number, altezza: number): string {
  const ritorno = punti(sotto, unita, altezza).reverse();
  return ritorno.length ? `${curva(sopra, unita, altezza)} L${ritorno[0]![0]} ${ritorno[0]![1]}${tratti(ritorno)} Z` : '';
}
