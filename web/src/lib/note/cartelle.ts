// Come le note si mettono in cartelle: le materie, le sottocartelle della classe e quelle personali.
import type { CartellaNote, NotaClasse } from '../api';

export interface NotaPersonale {
  id: string; title: string; body: string; tag_id: string | null;
  /** Cartella scelta dalla persona, con «/» tra un livello e l'altro. */
  folder: string;
  created_at: number; updated_at: number;
}

/** Una riga degli elenchi, da qualunque parte venga. */
export type Voce =
  | { genere: 'classe'; chiave: string; nota: NotaClasse; titolo: string; corpo: string; materia: string | null; quando: number }
  | { genere: 'personale'; chiave: string; nota: NotaPersonale; titolo: string; corpo: string; materia: string | null; quando: number; attesa: boolean; errore?: string };

/** Quello che l'autore (o chi approva) sta guardando: la versione in attesa, se c'è. */
export const corrente = (n: NotaClasse) => n.draft ?? n;

export function voceClasse(n: NotaClasse, io: string): Voce {
  // Nell'elenco il titolo in attesa lo vede solo chi l'ha scritto o se la nota non è ancora uscita.
  const c = n.draft && (!n.published || n.author_id === io) ? n.draft : n;
  return { genere: 'classe', chiave: n.id, nota: n, titolo: c.title, corpo: c.body, materia: c.tag_id, quando: n.updated_at };
}

/** Dove si è: tutte le mie, solo private, una materia, una cartella, o ciò che aspetta approvazione. */
export type Luogo =
  | { tipo: 'mie' } | { tipo: 'private' } | { tipo: 'approvare' }
  | { tipo: 'materia'; id: string | null }
  | { tipo: 'cartella'; id: string }
  | { tipo: 'personale'; percorso: string };

export const scriviLuogo = (l: Luogo): string =>
  l.tipo === 'materia' ? `m.${l.id ?? ''}` : l.tipo === 'cartella' ? `c.${l.id}` : l.tipo === 'personale' ? `p.${l.percorso}` : l.tipo;

export function leggiLuogo(testo: string): Luogo | null {
  if (testo === 'mie' || testo === 'private' || testo === 'approvare') return { tipo: testo };
  const resto = testo.slice(2);
  if (testo.startsWith('m.')) return { tipo: 'materia', id: resto || null };
  if (testo.startsWith('c.')) return { tipo: 'cartella', id: resto };
  if (testo.startsWith('p.')) return { tipo: 'personale', percorso: resto };
  return null;
}

export const daApprovare = (n: NotaClasse, io: string): boolean => n.can_review && n.draft?.status === 'pending' && n.author_id !== io;

export function nelLuogo(v: Voce, l: Luogo, io: string): boolean {
  if (l.tipo === 'private') return v.genere === 'personale';
  if (l.tipo === 'mie') return v.genere === 'personale' || v.nota.author_id === io;
  if (l.tipo === 'approvare') return v.genere === 'classe' && daApprovare(v.nota, io);
  if (l.tipo === 'personale') return v.genere === 'personale' && (v.nota.folder === l.percorso || v.nota.folder.startsWith(`${l.percorso}/`));
  if (v.genere !== 'classe') return false;
  const c = !v.nota.published && v.nota.draft ? v.nota.draft : v.nota;
  // Nella materia stanno le note senza sottocartella; le altre si trovano aprendo la loro.
  return l.tipo === 'cartella' ? c.folder_id === l.id : c.tag_id === l.id && !c.folder_id;
}

/** «Analisi / Limiti /  » diventa «Analisi/Limiti». */
export const pulisciPercorso = (s: string): string => s.split('/').map((p) => p.trim()).filter(Boolean).slice(0, 5).join('/').slice(0, 120);

export interface Ramo { percorso: string; nome: string; livello: number; quante: number }
/** Le cartelle personali, ricavate dai percorsi delle note: ogni livello compare una volta. */
export function alberoPersonale(note: NotaPersonale[]): Ramo[] {
  const quante = new Map<string, number>();
  for (const n of note) {
    const parti = n.folder ? n.folder.split('/') : [];
    parti.forEach((_, i) => { const p = parti.slice(0, i + 1).join('/'); quante.set(p, (quante.get(p) ?? 0) + 1); });
  }
  return [...quante.keys()].sort((a, b) => a.split('/').join('\u0000').localeCompare(b.split('/').join('\u0000'), undefined, { sensitivity: 'base' }))
    .map((p) => ({ percorso: p, nome: p.slice(p.lastIndexOf('/') + 1), livello: p.split('/').length - 1, quante: quante.get(p)! }));
}

/** Le sottocartelle di una materia in ordine di lettura, ognuna con la sua profondità. */
export function alberoCartelle(cartelle: CartellaNote[], materia: string | null): (CartellaNote & { livello: number })[] {
  const dentro = cartelle.filter((c) => c.tag_id === materia);
  const ids = new Set(dentro.map((c) => c.id));
  const out: (CartellaNote & { livello: number })[] = [];
  const scendi = (padre: string | null, livello: number) => {
    for (const c of dentro.filter((c) => (c.parent_id && ids.has(c.parent_id) ? c.parent_id : null) === padre)) {
      out.push({ ...c, livello });
      if (livello < 8) scendi(c.id, livello + 1);
    }
  };
  scendi(null, 0);
  return out;
}

const semplice = (s: string) => s.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase();
export const trova = (voci: Voce[], cosa: string): Voce[] => {
  const parole = semplice(cosa).split(/\s+/).filter(Boolean);
  return parole.length ? voci.filter((v) => { const t = semplice(`${v.titolo} ${v.corpo}`); return parole.every((p) => t.includes(p)); }) : voci;
};
export type Ordine = 'recenti' | 'titolo';
export const ordina = (voci: Voce[], come: Ordine): Voce[] =>
  [...voci].sort((a, b) => (come === 'titolo' ? a.titolo.localeCompare(b.titolo, undefined, { numeric: true, sensitivity: 'base' }) : b.quando - a.quando));
