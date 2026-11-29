// Le versioni nuove arrivano da sole: l'app le cerca quando torna in primo piano e si ricarica appena può.

const OGNI = 15 * 60_000;

/** Ricaricare ora farebbe perdere qualcosa: una finestra aperta, un modulo iniziato, una chiave da copiare. */
const occupata = (): boolean =>
  document.querySelector('dialog[open], [data-non-ricaricare]') !== null
  || [...document.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>('input:not([type=checkbox], [type=radio], [type=file]), textarea')]
    .some((campo) => campo.value !== '');

export function tieniAggiornata(): void {
  // In sviluppo non c'è il service worker; senza HTTPS il browser non lo offre.
  if (import.meta.env.DEV || !('serviceWorker' in navigator)) return;
  const sw = navigator.serviceWorker;

  // Il service worker nuovo ricarica le pagine che non rispondono (le versioni precedenti): questa risponde.
  sw.addEventListener('message', (e) => { if (e.data === 'th-ti-ricarichi-da-sola') e.ports[0]?.postMessage(true); });
  sw.startMessages();

  // La prima presa in carico, appena installata l'app, non è un aggiornamento.
  let controllata = sw.controller !== null;
  let pronta = false;
  const ricarica = () => { if (pronta && !occupata()) { pronta = false; location.reload(); } };
  sw.addEventListener('controllerchange', () => {
    if (!controllata) { controllata = true; return; }
    pronta = true;
    ricarica();
  });
  setInterval(ricarica, 5_000);

  void sw.register('/sw.js', { scope: '/', updateViaCache: 'none' }).then((registrazione) => {
    const cerca = () => { if (document.visibilityState === 'visible') registrazione.update().catch(() => { /* offline */ }); };
    document.addEventListener('visibilitychange', () => { cerca(); ricarica(); });
    addEventListener('online', cerca);
    setInterval(cerca, OGNI);
    cerca();
  }).catch(() => { /* senza service worker l'app funziona lo stesso, solo non offline */ });
}
