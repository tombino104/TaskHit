// Scorrere il calendario, o gli eventi aperti, con il dito o con il trackpad oltre che con le frecce.

/** Il verso di una strisciata: 1 avanti (verso sinistra), -1 indietro, 0 se non è orizzontale. */
export const versoStrisciata = (dx: number, dy: number): -1 | 0 | 1 =>
  Math.abs(dx) < 50 || Math.abs(dx) < Math.abs(dy) * 1.5 ? 0 : dx < 0 ? 1 : -1;

/** Ai bordi dello schermo il gesto è quello del telefono per tornare indietro. */
const BORDO = 24;

/** Dentro una zona che scorre già in orizzontale il gesto resta suo. */
function scorreDaSe(da: EventTarget | null, fino: HTMLElement): boolean {
  for (let el = da as HTMLElement | null; el && el !== fino; el = el.parentElement) {
    if (el.scrollWidth > el.clientWidth + 1 && /auto|scroll/.test(getComputedStyle(el).overflowX)) return true;
  }
  return false;
}

export function scorrimento(nodo: HTMLElement, vai: (verso: -1 | 1) => void) {
  let inizio: { x: number; y: number } | null = null;
  let somma = 0;
  let fatto = false;
  let pausa: ReturnType<typeof setTimeout> | undefined;

  const tocca = (e: TouchEvent) => {
    const p = e.touches[0];
    const valido = e.touches.length === 1 && p && p.clientX > BORDO && p.clientX < innerWidth - BORDO && !scorreDaSe(e.target, nodo);
    inizio = valido ? { x: p.clientX, y: p.clientY } : null;
  };
  const lascia = (e: TouchEvent) => {
    const p = e.changedTouches[0];
    if (!inizio || !p) return;
    const verso = versoStrisciata(p.clientX - inizio.x, p.clientY - inizio.y);
    inizio = null;
    if (verso) vai(verso);
  };
  const annulla = () => (inizio = null);
  // Un gesto sul trackpad arriva come tanti piccoli passi: conta una volta sola finché non si ferma.
  const ruota = (e: WheelEvent) => {
    if (e.ctrlKey || Math.abs(e.deltaX) <= Math.abs(e.deltaY) || scorreDaSe(e.target, nodo)) return;
    e.preventDefault();
    clearTimeout(pausa);
    pausa = setTimeout(() => { somma = 0; fatto = false; }, 250);
    somma += e.deltaX;
    if (!fatto && Math.abs(somma) > 60) { fatto = true; vai(somma > 0 ? 1 : -1); }
  };

  nodo.addEventListener('touchstart', tocca, { passive: true });
  nodo.addEventListener('touchend', lascia);
  nodo.addEventListener('touchcancel', annulla);
  nodo.addEventListener('wheel', ruota, { passive: false });
  return {
    update(nuovo: (verso: -1 | 1) => void) { vai = nuovo; },
    destroy() {
      clearTimeout(pausa);
      nodo.removeEventListener('touchstart', tocca);
      nodo.removeEventListener('touchend', lascia);
      nodo.removeEventListener('touchcancel', annulla);
      nodo.removeEventListener('wheel', ruota);
    },
  };
}
