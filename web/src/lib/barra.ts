// Menù laterale compresso o no: è una comodità di questo dispositivo.
const CHIAVE = 'taskhit.barra-compressa';

export function barraCompressa(): boolean {
  try { return localStorage.getItem(CHIAVE) === 'si'; } catch { return false; }
}

export function ricordaBarra(compressa: boolean): void {
  try { if (compressa) localStorage.setItem(CHIAVE, 'si'); else localStorage.removeItem(CHIAVE); } catch { /* storage non disponibile */ }
}
