// Chat dei rappresentanti: le funzioni pure dietro la pagina (unire le pagine, raggruppare, contare).
import type { ChatInBreve, Inbox, MessaggioChat } from './api';

/** Le chat di chi è rappresentante in una classe con almeno un altro rappresentante. */
export const chatDisponibili = (inbox: Pick<Inbox, 'chats'> | null | undefined): ChatInBreve[] => inbox?.chats ?? [];

/** I messaggi nuovi in tutte le chat. */
export const nonLettiInChat = (inbox: Pick<Inbox, 'chats'> | null | undefined): number =>
  chatDisponibili(inbox).reduce((n, c) => n + c.unread, 0);

/**
 * Aggiunge l'ultima pagina arrivata dal server a quello che si sta guardando.
 * La pagina è la verità per il tratto che copre (così spariscono i messaggi eliminati);
 * quelli più vecchi, caricati prima, restano solo se la pagina non arriva fino all'inizio.
 * I messaggi ancora in partenza (id negativo) li toglie chi li ha mandati.
 */
export function unisci(prima: MessaggioChat[], pagina: MessaggioChat[], altri: boolean): MessaggioChat[] {
  const inPartenza = prima.filter((m) => m.id < 0);
  if (!altri || !pagina.length) return [...pagina, ...inPartenza];
  const primo = pagina[0]!.id;
  return [...prima.filter((m) => m.id > 0 && m.id < primo), ...pagina, ...inPartenza];
}

/** Mette in cima i messaggi più vecchi appena caricati, senza doppioni. */
export function precedenti(prima: MessaggioChat[], vecchi: MessaggioChat[]): MessaggioChat[] {
  const gia = new Set(prima.map((m) => m.id));
  return [...vecchi.filter((m) => !gia.has(m.id)), ...prima];
}

/** Il primo messaggio altrui non ancora letto: lì va la riga «Nuovi messaggi». */
export const primoNuovo = (messaggi: MessaggioChat[], letto: number): number | undefined =>
  messaggi.find((m) => m.id > letto && !m.mine)?.id;

/** Messaggi vicini dello stesso autore stanno insieme: il nome si scrive solo sul primo, l'ora sull'ultimo. */
const STACCO = 5 * 60;

export interface Voce { m: MessaggioChat; primo: boolean; ultimo: boolean }
export interface Giorno { chiave: string; at: number; voci: Voce[] }

const giornoDi = (secondi: number): string => {
  const d = new Date(secondi * 1000);
  return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
};

/** I messaggi divisi per giorno, con i gruppetti dello stesso autore. */
export function perGiorno(messaggi: MessaggioChat[]): Giorno[] {
  const out: Giorno[] = [];
  messaggi.forEach((m, i) => {
    const chiave = giornoDi(m.at);
    let g = out.at(-1);
    if (g?.chiave !== chiave) { g = { chiave, at: m.at, voci: [] }; out.push(g); }
    const prima = messaggi[i - 1], dopo = messaggi[i + 1];
    const insieme = (a?: MessaggioChat, b?: MessaggioChat) =>
      !!a && !!b && a.author.id === b.author.id && giornoDi(a.at) === giornoDi(b.at) && Math.abs(b.at - a.at) < STACCO;
    g.voci.push({ m, primo: !insieme(prima, m), ultimo: !insieme(m, dopo) });
  });
  return out;
}
