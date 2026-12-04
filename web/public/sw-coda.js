// Parte del service worker: manda gli eventi rimasti in attesa anche ad app chiusa.
// Lavora sulla copia della coda tenuta in cache da src/lib/coda.ts (il localStorage da qui non si vede)
// e segna quelli arrivati, che l'app toglie dalla sua coda alla prima sincronizzazione.
const CODA = '/th-coda';
const SPEDITI = '/th-inviati';

const lista = async (cache, chiave) => {
  try { const v = await (await cache.match(chiave)).json(); return Array.isArray(v) ? v : []; } catch { return []; }
};
const salva = (cache, chiave, v) => cache.put(chiave, new Response(JSON.stringify(v), { headers: { 'content-type': 'application/json' } }));

const chiedi = (method, url, body) => fetch(url, {
  method, credentials: 'same-origin', cache: 'no-store',
  headers: body && { 'content-type': 'application/json' }, body: body && JSON.stringify(body),
});
/** Errori che passano da soli: server in difficoltà, sessione scaduta, troppe richieste. */
const passeggero = (stato) => stato === 401 || stato === 429 || stato >= 500;

/** Fallisce se il server non risponde: il browser allora riprova più avanti. */
async function spedisci() {
  // Con l'app in primo piano ci pensa lei.
  const pagine = await self.clients.matchAll({ type: 'window' });
  if (pagine.some((p) => p.visibilityState === 'visible')) return;

  const cache = await caches.open('th-coda');
  const voci = await lista(cache, CODA);
  if (!voci.some((v) => v.errore === undefined)) return;

  const io = await chiedi('GET', '/api/me');
  if (io.status === 401) return; // serve rientrare nell'app
  if (!io.ok) throw new Error('server');
  const utente = (await io.json()).id;

  for (const { id } of voci) {
    // Riletta ogni volta: nel frattempo può essere stata corretta o eliminata.
    const v = (await lista(cache, CODA)).find((x) => x.id === id);
    // Solo quelle di chi ha la sessione aperta; quelle rifiutate restano all'app, che mostra il motivo.
    if (!v || v.utente !== utente || v.errore !== undefined) continue;
    const esito = await chiedi('POST', '/api/events', v.privato
      ? { visibility: 'private', id, payload: v.payload }
      : { visibility: 'public', id, data: v.dati, note: v.nota, publish_at: v.publish_at, series: v.serie });
    if (passeggero(esito.status)) throw new Error('server');
    if (!esito.ok) continue;
    // Una pagina al posto della risposta (rete con accesso, intermediario) non vale come arrivato.
    if (typeof (await esito.json()).status !== 'string') throw new Error('server');
    if (v.privato && v.promemoria.length) {
      const avvisi = await chiedi('PUT', `/api/events/${encodeURIComponent(id)}/reminders`, { times: v.promemoria });
      if (passeggero(avvisi.status)) throw new Error('server');
    }
    await salva(cache, SPEDITI, [...await lista(cache, SPEDITI), id]);
    await salva(cache, CODA, (await lista(cache, CODA)).filter((x) => x.id !== id));
  }
}

let inCorso;
const spedisciCoda = () => (inCorso ??= spedisci().finally(() => { inCorso = undefined; }));

// Android e computer con Chrome o Edge: parte quando torna la connessione, anche ad app chiusa.
self.addEventListener('sync', (evento) => { if (evento.tag === 'th-coda') evento.waitUntil(spedisciCoda()); });
// Dove non c'è (iPhone, Safari, Firefox) si approfitta di ogni notifica che sveglia il service worker.
self.addEventListener('push', (evento) => { evento.waitUntil(spedisciCoda().catch(() => { /* alla prossima occasione */ })); });
