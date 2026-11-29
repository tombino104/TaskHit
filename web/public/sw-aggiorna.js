// Incluso nel service worker. Le versioni di TaskHit fino alla 0.12.0 non sanno ricaricarsi dopo un
// aggiornamento: lo fa il service worker nuovo. Le pagine più recenti rispondono e scelgono il momento da sole.
let sostituisce = false;
self.addEventListener('install', () => { sostituisce = !!self.registration.active; });

const siRicaricaDaSola = (pagina) => new Promise((rispondi) => {
  const canale = new MessageChannel();
  const attesa = setTimeout(() => rispondi(false), 3000);
  canale.port1.onmessage = () => { clearTimeout(attesa); rispondi(true); };
  pagina.postMessage('th-ti-ricarichi-da-sola', [canale.port2]);
});

self.addEventListener('activate', (evento) => {
  if (!sostituisce) return;
  evento.waitUntil(self.clients.claim().then(async () => {
    const pagine = await self.clients.matchAll({ type: 'window' });
    await Promise.all(pagine.map(async (pagina) => {
      // La navigazione non si aspetta: per completarsi vuole il service worker già attivo.
      if (!(await siRicaricaDaSola(pagina))) pagina.navigate(pagina.url).catch(() => {});
    }));
  }));
});
