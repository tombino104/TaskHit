// Parte del service worker: mostra le notifiche inviate dal server e apre la pagina giusta al tocco.
self.addEventListener('push', (evento) => {
  let dati = {};
  try { dati = evento.data.json(); } catch { /* notifica senza contenuto leggibile */ }
  // Va mostrata sempre: chi riceve e non mostra perde il permesso (soprattutto su iPhone).
  evento.waitUntil(self.registration.showNotification(dati.title || 'TaskHit', {
    body: dati.body || '',
    tag: dati.tag || undefined,
    icon: '/icon-192.png',
    data: { url: typeof dati.url === 'string' && dati.url.startsWith('/#/') ? dati.url : '/' },
  }));
});

self.addEventListener('notificationclick', (evento) => {
  evento.notification.close();
  const url = (evento.notification.data && evento.notification.data.url) || '/';
  evento.waitUntil((async () => {
    const aperte = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
    if (!aperte.length) return self.clients.openWindow(url);
    // L'app è già aperta: si porta avanti e le si dice dove andare, senza ricaricarla.
    aperte[0].postMessage({ tipo: 'th-apri', hash: url.slice(1) });
    return aperte[0].focus();
  })());
});
