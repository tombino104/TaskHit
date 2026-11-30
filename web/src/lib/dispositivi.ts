// Che dispositivo è: lo dice l'app stessa; per gli accessi vecchi si ricava dallo user agent.
import { t } from './i18n';
import type { DescrizioneDispositivo, Dispositivo } from './api';

export interface Indizi { ua: string; /** Punti di tocco: un iPad si presenta come un Mac. */ tocco?: number; modello?: string; installata?: boolean }

export function descrivi({ ua, tocco = 0, modello = '', installata = false }: Indizi): DescrizioneDispositivo {
  const browser = /Edg(A|iOS)?\//.test(ua) ? 'Edge' : /OPR\//.test(ua) ? 'Opera' : /SamsungBrowser/.test(ua) ? 'Samsung Internet'
    : /Firefox|FxiOS/.test(ua) ? 'Firefox' : /Chrome|CriOS/.test(ua) ? 'Chrome' : /Safari|iPhone|iPad/.test(ua) ? 'Safari' : '';
  const d = (kind: DescrizioneDispositivo['kind'], system: DescrizioneDispositivo['system'], model = '') =>
    ({ kind, system, model: model.slice(0, 60), browser, installed: installata });
  if (/iPhone|iPod/.test(ua)) return d('telefono', 'iphone');
  if (/iPad/.test(ua) || (/Macintosh/.test(ua) && tocco > 1)) return d('tablet', 'ipad');
  if (/Android/.test(ua)) {
    // Chrome nasconde il modello nello user agent (resta «K»): lo si chiede a parte.
    const scritto = /Android [\d.]+; ([^;)]+?)(?: Build\/[^;)]*)?[;)]/.exec(ua)?.[1] ?? '';
    return d(/Mobile/.test(ua) ? 'telefono' : 'tablet', 'android', modello || (/^(K|wv|Mobile|rv:.*)$/.test(scritto) ? '' : scritto));
  }
  if (/CrOS/.test(ua)) return d('computer', 'chromeos');
  if (/Macintosh|Mac OS X/.test(ua)) return d('computer', 'mac');
  if (/Windows/.test(ua)) return d('computer', 'windows');
  if (/Linux|X11/.test(ua)) return d('computer', 'linux');
  return d('computer', 'altro');
}

/** La descrizione di questo dispositivo. */
export async function questoDispositivo(): Promise<DescrizioneDispositivo> {
  const dati = (navigator as { userAgentData?: { getHighEntropyValues(v: string[]): Promise<{ model?: string }> } }).userAgentData;
  const modello = await dati?.getHighEntropyValues(['model']).then((v) => v.model, () => '') ?? '';
  return descrivi({ ua: navigator.userAgent, tocco: navigator.maxTouchPoints, modello, installata: matchMedia('(display-mode: standalone)').matches });
}

export const descrizioneDi = (d: Dispositivo): DescrizioneDispositivo => d.device ?? descrivi({ ua: d.user_agent ?? '' });

export function nomeDispositivo(d: DescrizioneDispositivo): string {
  if (d.model) return d.model;
  if (d.system === 'android') return d.kind === 'tablet' ? t('Tablet Android') : t('Telefono Android');
  return { iphone: 'iPhone', ipad: 'iPad', mac: 'Mac', windows: t('PC Windows'), chromeos: 'Chromebook', linux: t('PC Linux'), altro: t('Dispositivo sconosciuto') }[d.system];
}
