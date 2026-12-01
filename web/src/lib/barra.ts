// Menù laterale compresso o no, ed elenco delle materie aperto o chiuso: comodità di questo dispositivo.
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
export const materieChiuse = ricorda('taskhit.materie-chiuse');
