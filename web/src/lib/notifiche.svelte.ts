// Notifiche push su questo dispositivo. Il permesso lo può chiedere solo un tocco dell'utente;
// da lì in poi l'app mantiene l'iscrizione da sé (nuovo accesso, chiave del server cambiata).
import { api, type PreferenzePush } from './api';
import { b64 } from './crypto';
import { t, linguaAttiva } from './i18n';
import { orariAvvisi, type Evento } from './events';

/** `installa`: iPhone e iPad le offrono solo all'app aggiunta alla schermata Home. */
export type Supporto = 'si' | 'installa' | 'no';
const SCELTA = 'th-push';
const RIMANDATO = 'th-push-invito';

const leggi = (k: string): string | null => { try { return localStorage.getItem(k); } catch { return null; } };
const scrivi = (k: string, v: string | null) => { try { if (v === null) localStorage.removeItem(k); else localStorage.setItem(k, v); } catch { /* ignora */ } };

function supporto(): Supporto {
  if (typeof window === 'undefined') return 'no';
  if ('serviceWorker' in navigator && 'PushManager' in window && 'Notification' in window) return 'si';
  const ios = /iPad|iPhone|iPod/.test(navigator.userAgent) || (navigator.userAgent.includes('Macintosh') && navigator.maxTouchPoints > 1);
  return ios && !matchMedia('(display-mode: standalone)').matches ? 'installa' : 'no';
}

export const notifiche = $state({
  supporto: supporto(),
  permesso: (typeof Notification === 'undefined' ? 'default' : Notification.permission) as NotificationPermission,
  attive: false,
  preferenze: null as PreferenzePush | null,
  invitoRimandato: leggi(RIMANDATO) !== null,
});

/** Il service worker pronto; in sviluppo o se la registrazione fallisce non arriva mai. */
function registrazione(): Promise<ServiceWorkerRegistration> {
  return Promise.race([
    navigator.serviceWorker.ready,
    new Promise<never>((_, no) => setTimeout(() => no(new Error(t('Le notifiche non sono pronte: riapri l’app e riprova.'))), 8_000)),
  ]);
}

const uguali = (a: ArrayBuffer | null | undefined, b: Uint8Array) => !!a && a.byteLength === b.length && new Uint8Array(a).every((x, i) => x === b[i]);

async function iscrivi(): Promise<void> {
  const reg = await registrazione();
  const stato = await api.statoPush();
  const chiave = b64.dec(stato.key);
  let iscritta = await reg.pushManager.getSubscription();
  // Dopo il ripristino di un backup la chiave del server può essere un'altra.
  if (iscritta && !uguali(iscritta.options.applicationServerKey, chiave)) { await iscritta.unsubscribe(); iscritta = null; }
  iscritta ??= await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: chiave as BufferSource });
  const { keys } = iscritta.toJSON();
  await api.iscriviPush({ endpoint: iscritta.endpoint, p256dh: keys!.p256dh!, auth: keys!.auth!, lang: linguaAttiva() });
  notifiche.preferenze = stato.prefs;
  notifiche.attive = true;
}

let allineato = '';
let verificatoAl = 0;
let incorso = false;
const OGNI = 5 * 60_000;
/**
 * Dopo ogni sincronizzazione (al massimo ogni cinque minuti): se su questo dispositivo le notifiche erano
 * volute, l'interruttore resta acceso anche se la rete cade, e l'iscrizione si rifà da sola se il server
 * l'ha persa o il browser ne ha un'altra.
 */
export async function allineaNotifiche(utente: string, ruolo: string): Promise<void> {
  if (ruolo === 'admin' || notifiche.supporto !== 'si' || incorso) return;
  if (allineato === utente && Date.now() - verificatoAl < OGNI) return;
  incorso = true;
  notifiche.permesso = Notification.permission;
  // La scelta sta nell'account; quella ricordata qui serve solo se il server non risponde.
  const ricordata = leggi(SCELTA) === utente && notifiche.permesso === 'granted';
  if (ricordata) notifiche.attive = true;
  try {
    const stato = await api.statoPush();
    const volute = stato.wanted && notifiche.permesso === 'granted';
    scrivi(SCELTA, stato.wanted ? utente : null);
    if (volute) {
      notifiche.attive = true;
      const mia = await (await registrazione()).pushManager.getSubscription();
      if (!mia || stato.endpoint !== mia.endpoint || !uguali(mia.options.applicationServerKey, b64.dec(stato.key))) await iscrivi();
      else notifiche.preferenze = stato.prefs;
    } else { notifiche.attive = false; notifiche.preferenze = stato.prefs; }
    allineato = utente; verificatoAl = Date.now();
  } catch { allineato = ''; /* si riprova alla prossima sincronizzazione */ }
  finally { incorso = false; }
}

/** Da chiamare direttamente dal tocco: iPhone rifiuta una richiesta di permesso arrivata dopo. */
export async function attivaNotifiche(utente: string, eventi: Evento[]): Promise<void> {
  notifiche.permesso = await Notification.requestPermission();
  if (notifiche.permesso !== 'granted') throw new Error(t('Le notifiche non sono state consentite.'));
  await iscrivi();
  scrivi(SCELTA, utente);
  // Gli avvisi degli eventi privati salvati prima li conosce solo il dispositivo.
  for (const e of eventi.filter((x) => x.privato && x.alerts.length)) {
    const orari = orariAvvisi(e.starts_at, e.alerts);
    if (orari.length) await api.promemoria(e.id, orari).catch(() => { /* si rifà al prossimo salvataggio */ });
  }
}

/** Toglie l'iscrizione di questo browser; quella sul server cade anche da sola con la sessione. */
async function scordaBrowser(): Promise<void> {
  scrivi(SCELTA, null);
  notifiche.attive = false;
  allineato = '';
  if (notifiche.supporto !== 'si') return;
  try { await (await (await navigator.serviceWorker.getRegistration())?.pushManager.getSubscription())?.unsubscribe(); } catch { /* ignora */ }
}

export async function disattivaNotifiche(): Promise<void> {
  await api.disiscriviPush();
  await scordaBrowser();
}
/** All'uscita volontaria. */
export const esciDalleNotifiche = scordaBrowser;
/** Sessione scaduta: la scelta resta, e al prossimo accesso l'iscrizione si rifà. */
export function sospendiNotifiche(): void { allineato = ''; notifiche.attive = false; notifiche.preferenze = null; }

export async function salvaPreferenze(p: PreferenzePush): Promise<void> {
  const prima = notifiche.preferenze;
  notifiche.preferenze = p;
  try { await api.preferenzePush(p); } catch (e) { notifiche.preferenze = prima; throw e; }
}

/** Le preferenze possono essere state cambiate da un altro dispositivo. */
export async function rileggiPreferenze(): Promise<void> {
  try { notifiche.preferenze = (await api.statoPush()).prefs; } catch { /* restano quelle di prima */ }
}

export function rimandaInvito(): void { scrivi(RIMANDATO, '1'); notifiche.invitoRimandato = true; }

/** Toccando una notifica con l'app aperta, il service worker dice quale pagina mostrare. */
export function ascoltaTocchi(): void {
  if (!('serviceWorker' in navigator)) return;
  navigator.serviceWorker.addEventListener('message', (e) => {
    if (e.data?.tipo === 'th-apri' && typeof e.data.hash === 'string' && e.data.hash.startsWith('#/')) location.hash = e.data.hash;
  });
  navigator.serviceWorker.startMessages();
}
