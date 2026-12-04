// Menù laterale compresso o no, e filtri aperti o chiusi: comodità di questo dispositivo.
function ricorda(chiave: string) {
  return {
    leggi(): boolean {
      try { return localStorage.getItem(chiave) === 'si'; } catch { return false; }
    },
    scrivi(si: boolean): void {
      try { if (si) localStorage.setItem(chiave, 'si'); else localStorage.removeItem(chiave); } catch { /* storage non disponibile */ }
    },
  };
}

export const barraCompressa = ricorda('taskhit.barra-compressa');
export const filtriChiusi = ricorda('taskhit.materie-chiuse');
