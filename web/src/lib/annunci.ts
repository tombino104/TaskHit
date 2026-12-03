// Annunci e menzioni: le funzioni pure dietro la bacheca nell'Inbox.
import type { Annuncio, Gruppo, Me, Membro, Meta } from './api';

/** Quelli più vecchi di così, una volta letti, passano nella cronologia. */
const GIORNI_IN_EVIDENZA = 7;

/** Dove si può scrivere un annuncio: solo il rappresentante, nei gruppi stabili di cui fa parte. */
export const gruppiPerAnnunci = (utente: Pick<Me, 'role'> | null | undefined, meta: Pick<Meta, 'groups'> | null | undefined): Gruppo[] =>
  utente?.role === 'rappresentante' ? (meta?.groups.filter((g) => g.mine && !g.work) ?? []) : [];

export function dividiAnnunci(annunci: Annuncio[], adesso: Date): { recenti: Annuncio[]; passati: Annuncio[] } {
  const limite = adesso.getTime() / 1000 - GIORNI_IN_EVIDENZA * 86_400;
  const recente = (a: Annuncio) => !a.read || a.at >= limite;
  return { recenti: annunci.filter(recente), passati: annunci.filter((a) => !recente(a)) };
}

/** Il testo a pezzi, con le menzioni da evidenziare. I nomi più lunghi hanno la precedenza. */
export function pezzi(testo: string, menzioni: Membro[]): { testo: string; chi?: string }[] {
  const nomi = [...menzioni].sort((a, b) => b.name.length - a.name.length);
  const out: { testo: string; chi?: string }[] = [];
  let fermo = 0;
  for (let i = testo.indexOf('@'); i >= 0; i = testo.indexOf('@', i + 1)) {
    if (i < fermo) continue;
    const m = nomi.find((p) => testo.startsWith(p.name, i + 1));
    if (!m) continue;
    if (i > fermo) out.push({ testo: testo.slice(fermo, i) });
    fermo = i + 1 + m.name.length;
    out.push({ testo: testo.slice(i, fermo), chi: m.id });
  }
  if (fermo < testo.length) out.push({ testo: testo.slice(fermo) });
  return out;
}

const semplice = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/** La menzione che si sta scrivendo prima del cursore: dove inizia la `@` e cosa c'è dopo. */
export function menzioneInCorso(testo: string, cursore: number): { da: number; cerca: string } | null {
  const trovata = /(^|\s)@([^@\n]{0,40})$/.exec(testo.slice(0, cursore));
  return trovata ? { da: cursore - trovata[2]!.length - 1, cerca: trovata[2]! } : null;
}

/** Chi proporre: il nome o il cognome iniziano con quello che si è scritto. */
export function suggerimenti(membri: Membro[], cerca: string, massimo = 6): Membro[] {
  const c = semplice(cerca);
  return membri
    .filter((m) => { const n = semplice(m.name); return n.startsWith(c) || n.split(/\s+/).some((p) => p.startsWith(c)); })
    .sort((a, b) => a.name.localeCompare(b.name))
    .slice(0, massimo);
}

/** Sostituisce quello che si stava scrivendo con la menzione completa. */
export function inserisciMenzione(testo: string, da: number, cursore: number, nome: string): { testo: string; cursore: number } {
  const dopo = testo.slice(cursore).replace(/^ /, '');
  const prima = `${testo.slice(0, da)}@${nome} `;
  return { testo: prima + dopo, cursore: prima.length };
}

/** Le persone ancora menzionate nel testo: cancellando il nome, la menzione sparisce. */
export const menzionati = (testo: string, membri: Membro[]): string[] =>
  [...new Set(pezzi(testo, membri).flatMap((p) => p.chi ?? []))];
