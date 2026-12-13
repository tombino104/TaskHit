// Le regole del gesto «scorri di lato per tornare indietro» (ui/StrisciaIndietro.svelte).

/** Quanto bisogna spostare il dito (in pixel) perché si torni indietro. */
export const SOGLIA = 90;
/** La striscia lungo i bordi dello schermo da cui parte il gesto del telefono. */
export const LARGO_BORDO = 24;

/** Il pulsante «Indietro» della pagina aperta, se c'è ed è visibile. */
export function indietroDellaPagina(): HTMLElement | null {
  for (const el of document.querySelectorAll<HTMLElement>('main .torna, main [data-indietro]')) {
    if (el.getClientRects().length && !el.closest('[inert]')) return el;
  }
  return null;
}

/**
 * Il gesto può partire da qui: non da un campo, da una finestra, da ciò che ha già un suo gesto di lato
 * (`data-gesto`) o da una zona che scorre di lato.
 */
export function partenzaLibera(da: EventTarget | null): boolean {
  let el = da instanceof Element ? da : null;
  if (!el || el.closest('input, textarea, select, dialog, [data-gesto], [contenteditable]')) return false;
  for (; el && el !== document.body; el = el.parentElement) {
    if (el.scrollWidth > el.clientWidth + 1 && /auto|scroll/.test(getComputedStyle(el).overflowX)) return false;
  }
  return true;
}
