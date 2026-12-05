// La sezione Note è stata tolta: si cancella anche ciò che aveva lasciato su questo dispositivo.
export function scordaLeNote(): void {
  try { indexedDB.deleteDatabase('th-note'); } catch { /* archivio non disponibile */ }
  try {
    for (const k of Object.keys(localStorage)) if (k.startsWith('th-bozza-nota:')) localStorage.removeItem(k);
  } catch { /* archivio non disponibile */ }
}
