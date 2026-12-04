// Che cosa si può collegare a un evento, e come si chiama ciò che è già collegato.
import type { CartellaNote, Collegamento, Collegato, Gruppo, Materia, NotaClasse } from '../api';
import { t } from '../i18n';
import { scriviLuogo } from './cartelle';

export interface Dati { note: NotaClasse[]; cartelle: CartellaNote[]; materie: Materia[]; gruppi: Gruppo[] }
export interface Scelta { chiave: string; nome: string; dove: string; cosa: Collegato }

const materia = (d: Dati, id: string | null) => d.materie.find((m) => m.id === id)?.name ?? t('Senza materia');
const gruppo = (d: Dati, id: string) => d.gruppi.find((g) => g.id === id)?.name ?? '';
const unisci = (...parti: string[]) => parti.filter(Boolean).join(' · ');

export function nomeDi(d: Dati, l: Collegamento): { nome: string; dove: string } {
  if (l.note_id) {
    const n = d.note.find((x) => x.id === l.note_id);
    return { nome: n?.title ?? t('Nota'), dove: unisci(materia(d, n?.tag_id ?? null), gruppo(d, l.group_id)) };
  }
  if (l.folder_id) {
    const c = d.cartelle.find((x) => x.id === l.folder_id);
    return { nome: c?.name ?? t('Cartella'), dove: unisci(materia(d, c?.tag_id ?? null), gruppo(d, l.group_id)) };
  }
  return { nome: materia(d, l.tag_id), dove: unisci(t('Cartella della materia'), gruppo(d, l.group_id)) };
}

export const destinazioneDi = (l: Collegamento): string =>
  l.note_id ? `#/nota/${l.note_id}` : `#/note/${encodeURIComponent(scriviLuogo(l.folder_id ? { tipo: 'cartella', id: l.folder_id } : { tipo: 'materia', id: l.tag_id }))}`;

const semplice = (s: string) => s.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase();

/** Note pubblicate, cartelle e materie che hanno qualcosa dentro, tolto ciò che è già collegato. */
export function collegabili(d: Dati, gia: Collegamento[], cerca: string): Scelta[] {
  const presi = new Set(gia.map((l) => l.note_id ?? l.folder_id ?? `${l.tag_id}.${l.group_id}`));
  const miei = new Set(d.gruppi.map((g) => g.id));
  const note = d.note.filter((n) => n.published && miei.has(n.group_id));
  const cartelle = d.cartelle.filter((c) => miei.has(c.group_id));
  const out: Scelta[] = [];
  for (const g of d.gruppi) {
    for (const m of d.materie) {
      if (presi.has(`${m.id}.${g.id}`) || !(note.some((n) => n.group_id === g.id && n.tag_id === m.id) || cartelle.some((c) => c.group_id === g.id && c.tag_id === m.id))) continue;
      out.push({ chiave: `m.${m.id}.${g.id}`, nome: m.name, dove: unisci(t('Cartella della materia'), g.name), cosa: { tag_id: m.id, group_id: g.id } });
    }
  }
  for (const c of cartelle) if (!presi.has(c.id)) out.push({ chiave: `c.${c.id}`, nome: c.name, dove: unisci(t('Cartella'), materia(d, c.tag_id), gruppo(d, c.group_id)), cosa: { folder_id: c.id } });
  for (const n of note) if (!presi.has(n.id)) out.push({ chiave: `n.${n.id}`, nome: n.title, dove: unisci(materia(d, n.tag_id), gruppo(d, n.group_id)), cosa: { note_id: n.id } });
  const parole = semplice(cerca).split(/\s+/).filter(Boolean);
  return parole.length ? out.filter((s) => { const testo = semplice(`${s.nome} ${s.dove}`); return parole.every((p) => testo.includes(p)); }) : out;
}
