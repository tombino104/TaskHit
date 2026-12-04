// Gruppi di scelte e schede da tastiera: Tab entra nel gruppo una volta sola, le frecce passano
// da una voce all'altra e la scelgono.

/** La voce a cui porta un tasto, partendo da `qui` tra `quante`; `null` se il tasto non riguarda il gruppo. */
export function destinazione(tasto: string, qui: number, quante: number): number | null {
  if (qui < 0 || !quante) return null;
  if (tasto === 'ArrowRight' || tasto === 'ArrowDown') return (qui + 1) % quante;
  if (tasto === 'ArrowLeft' || tasto === 'ArrowUp') return (qui - 1 + quante) % quante;
  if (tasto === 'Home') return 0;
  if (tasto === 'End') return quante - 1;
  return null;
}

const VOCI = '[role="radio"], [role="tab"]';
const scelta = (v: Element) => v.getAttribute('aria-checked') === 'true' || v.getAttribute('aria-selected') === 'true';

export function frecce(gruppo: HTMLElement): () => void {
  const tutte = () => [...gruppo.querySelectorAll<HTMLButtonElement>(VOCI)];
  /** Solo la voce scelta (o la prima) si raggiunge con Tab. */
  const ordina = () => {
    const attive = tutte().filter((v) => !v.disabled);
    const porta = attive.find(scelta) ?? attive[0];
    for (const v of tutte()) v.tabIndex = v === porta ? 0 : -1;
  };
  const premuto = (e: KeyboardEvent) => {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    const attive = tutte().filter((v) => !v.disabled);
    const i = destinazione(e.key, attive.indexOf(e.target as HTMLButtonElement), attive.length);
    if (i === null) return;
    // Fermato qui: le stesse frecce in calendario ed eventi cambiano pagina.
    e.preventDefault();
    e.stopPropagation();
    attive[i]!.focus();
    if (!scelta(attive[i]!)) attive[i]!.click();
  };
  const guarda = new MutationObserver(ordina);
  guarda.observe(gruppo, { subtree: true, childList: true, attributes: true, attributeFilter: ['aria-checked', 'aria-selected', 'disabled'] });
  gruppo.addEventListener('keydown', premuto);
  ordina();
  return () => { guarda.disconnect(); gruppo.removeEventListener('keydown', premuto); };
}
