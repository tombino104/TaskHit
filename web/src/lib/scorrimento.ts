// Scorrere il calendario, o gli eventi aperti, con il dito o con il trackpad oltre che con le frecce.

/** Il verso di una strisciata: 1 avanti (verso sinistra), -1 indietro, 0 se non è orizzontale. */
export const versoStrisciata = (dx: number, dy: number): -1 | 0 | 1 =>
  Math.abs(dx) < 50 || Math.abs(dx) < Math.abs(dy) * 1.5 ? 0 : dx < 0 ? 1 : -1;

/** Quanto bisogna spingere sul trackpad (in pixel) perché cambi pagina. */
const SOGLIA = 150;

/**
 * Un gesto sul trackpad arriva come tanti piccoli passi (poi l'inerzia): conta una volta sola finché non si ferma.
 * Un gesto nuovo, senza pausa, si riconosce perché la spinta torna a crescere di netto: i piccoli sbalzi non bastano.
 */
export function trackpad() {
  let somma = 0, prima = 0, fatto = false;
  return {
    passo(dx: number): -1 | 0 | 1 {
      const forza = Math.abs(dx);
      if (fatto && forza > Math.max(prima * 2, prima + 25)) { somma = 0; fatto = false; }
      prima = forza;
      somma += dx;
      if (fatto || Math.abs(somma) <= SOGLIA) return 0;
      fatto = true;
      return somma > 0 ? 1 : -1;
    },
    fermo() { somma = 0; prima = 0; fatto = false; },
  };
}

/** Le frecce della tastiera: 1 avanti, -1 indietro; 0 se il tasto serve ad altro (si scrive, o è aperta una finestra). */
export function versoFreccia(e: Pick<KeyboardEvent, 'key' | 'altKey' | 'ctrlKey' | 'metaKey' | 'shiftKey' | 'target'>): -1 | 0 | 1 {
  const verso = e.key === 'ArrowLeft' ? -1 : e.key === 'ArrowRight' ? 1 : 0;
  if (!verso || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return 0;
  return (e.target as Partial<Element> | null)?.closest?.('input, textarea, select, dialog') ? 0 : verso;
}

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
  const conta = trackpad();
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
  // Cambiando evento sparisce l'elemento sotto il cursore: il browser continua a mandare i passi a quello,
  // perciò si ascolta sulla finestra.
  const ruota = (e: WheelEvent) => {
    const da = e.target as Node | null;
    if (da?.isConnected && !nodo.contains(da)) return;
    if (e.ctrlKey || Math.abs(e.deltaX) <= Math.abs(e.deltaY) * 1.5 || (da?.isConnected && scorreDaSe(da, nodo))) return;
    e.preventDefault();
    clearTimeout(pausa);
    pausa = setTimeout(conta.fermo, 250);
    const verso = conta.passo(e.deltaX);
    if (verso) vai(verso);
  };

  // Il gesto di lato qui è suo: «scorri per tornare indietro» parte solo dai bordi.
  nodo.dataset.gesto = '';
  nodo.addEventListener('touchstart', tocca, { passive: true });
  nodo.addEventListener('touchend', lascia);
  nodo.addEventListener('touchcancel', annulla);
  addEventListener('wheel', ruota, { passive: false, capture: true });
  return {
    update(nuovo: (verso: -1 | 1) => void) { vai = nuovo; },
    destroy() {
      clearTimeout(pausa);
      delete nodo.dataset.gesto;
      nodo.removeEventListener('touchstart', tocca);
      nodo.removeEventListener('touchend', lascia);
      nodo.removeEventListener('touchcancel', annulla);
      removeEventListener('wheel', ruota, { capture: true });
    },
  };
}
