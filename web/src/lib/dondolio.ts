// I foglietti appesi in bacheca oscillano un poco mentre si scorre, poi si fermano: una molla smorzata.
import { ridotte } from './anima';

const RIGIDEZZA = 80;
const ATTRITO = 5;
const MASSIMO = 3;

export interface Moto { angolo: number; velocita: number }
export const FERMO: Moto = { angolo: 0, velocita: 0 };
const entro = (n: number, limite: number) => Math.max(-limite, Math.min(limite, n));

/** Lo scorrimento (in pixel) dà una spinta. */
export const spinta = (m: Moto, pixel: number): Moto => ({ angolo: m.angolo, velocita: entro(m.velocita + pixel * .3, 40) });

/** Un istante dopo (in secondi). Quasi ferma, si ferma del tutto. */
export function passo(m: Moto, secondi: number): Moto {
  const velocita = m.velocita - (RIGIDEZZA * m.angolo + ATTRITO * m.velocita) * secondi;
  const angolo = entro(m.angolo + velocita * secondi, MASSIMO);
  return Math.abs(angolo) < .02 && Math.abs(velocita) < .1 ? FERMO : { angolo, velocita };
}

/** Sul contenitore dei foglietti: scrive in `--vento` di quanto pendono in questo momento. */
export function dondolio(nodo: HTMLElement) {
  if (ridotte()) return;
  let moto = FERMO, quadro = 0, prima = 0, y = scrollY;
  const anima = (t: number) => {
    moto = passo(moto, Math.min(.032, (t - prima) / 1000));
    prima = t;
    nodo.style.setProperty('--vento', `${moto.angolo.toFixed(3)}deg`);
    quadro = moto === FERMO ? 0 : requestAnimationFrame(anima);
  };
  const scorre = () => {
    moto = spinta(moto, scrollY - y);
    y = scrollY;
    if (!quadro) { prima = performance.now(); quadro = requestAnimationFrame(anima); }
  };
  addEventListener('scroll', scorre, { passive: true });
  return { destroy() { removeEventListener('scroll', scorre); cancelAnimationFrame(quadro); } };
}
