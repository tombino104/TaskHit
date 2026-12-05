// I collegamenti di un evento a risorse che stanno altrove (slide, documenti, video).
import type { Link } from './api';

export const MASSIMO_LINK = 10;
const LUNGHEZZA = 1000;

const diWeb = (url: string): boolean => /^https?:\/\//i.test(url);

/** Da ciò che si scrive o si incolla all'indirizzo da salvare; `null` se non è una pagina web. */
export function indirizzo(testo: string): string | null {
  const s = testo.trim();
  if (!s || /\s/.test(s)) return null;
  try {
    const u = new URL(/^[a-z][a-z0-9+.-]*:/i.test(s) ? s : `https://${s}`);
    return diWeb(u.href) && u.hostname.includes('.') && u.href.length <= LUNGHEZZA ? u.href : null;
  } catch { return null; }
}

/** Il sito a cui porta, da mostrare sempre: il nome da solo non lo dice. */
export function sito(url: string): string {
  try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return url; }
}

/** Solo ciò che è sicuro aprire. */
export const apribili = (link: Link[] | undefined): Link[] => (link ?? []).filter((l) => diWeb(l.url));

/** In una riga, per confrontare due versioni: l'indirizzo c'è per intero. */
export const testoLink = (link: Link[] | undefined): string => (link ?? []).map((l) => (l.name ? `${l.name} (${l.url})` : l.url)).join(', ') || '—';
