// Ricaricare l'app a mano: tirando verso il basso sul telefono, o con il pulsante nella colonna laterale.
import { t } from './i18n';

/** Quanto si aspetta la ricerca di una versione nuova prima di ricaricare comunque. */
const ATTESA = 3_000;

/** Vero dopo aver scritto in un modulo della pagina aperta; le ricerche non contano. */
let scritto = false;
if (typeof document !== 'undefined') {
  document.addEventListener('input', (e) => { if ((e.target as HTMLInputElement).type !== 'search') scritto = true; }, true);
  addEventListener('hashchange', () => (scritto = false));
}

export async function ricaricaApp(): Promise<void> {
  const daPerdere = scritto || document.querySelector('dialog[open], [data-non-ricaricare]') !== null;
  if (daPerdere && !confirm(t('Ricaricando perdi quello che non hai salvato. Ricaricare?'))) return;
  const cerca = navigator.serviceWorker?.getRegistration().then((r) => r?.update()).catch(() => { /* offline */ });
  await Promise.race([cerca, new Promise((fatto) => setTimeout(fatto, ATTESA))]);
  location.reload();
}
