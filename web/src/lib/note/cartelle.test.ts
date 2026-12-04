import { describe, expect, it } from 'vitest';
import type { CartellaNote, NotaClasse } from '../api';
import { alberoCartelle, alberoPersonale, leggiLuogo, nelLuogo, pulisciPercorso, scriviLuogo, trova, voceClasse, type Luogo, type NotaPersonale, type Voce } from './cartelle';

const classe = (extra: Partial<NotaClasse> = {}): NotaClasse => ({
  id: 'n', group_id: 'g', author_id: 'anna', author: 'Anna', tag_id: 't', folder_id: null, title: 'Limiti', body: 'epsilon', published: true, draft: null,
  rev: 1, created_at: 1, updated_at: 1, updated_by: 'Anna', can_edit: false, can_review: false, can_delete: false, ...extra,
});
const mia = (folder: string): NotaPersonale => ({ id: folder, title: folder, body: '', tag_id: null, folder, created_at: 1, updated_at: 1 });

describe('cartelle delle note', () => {
  it('il luogo sta nell’indirizzo', () => {
    const luoghi: Luogo[] = [{ tipo: 'mie' }, { tipo: 'private' }, { tipo: 'materia', id: null }, { tipo: 'materia', id: 'abc' }, { tipo: 'cartella', id: 'x' }, { tipo: 'personale', percorso: 'A/B' }];
    for (const l of luoghi) expect(leggiLuogo(scriviLuogo(l))).toEqual(l);
    expect(leggiLuogo('boh')).toBeNull();
  });

  it('mette ogni nota al suo posto', () => {
    const c = voceClasse(classe(), 'luca');
    const p: Voce = { genere: 'personale', chiave: 'p', nota: mia('A/B'), titolo: 'A', corpo: '', materia: null, quando: 1, attesa: false };
    expect(nelLuogo(c, { tipo: 'materia', id: 't' }, 'luca')).toBe(true);
    expect(nelLuogo(c, { tipo: 'mie' }, 'luca')).toBe(false);
    expect(nelLuogo(c, { tipo: 'mie' }, 'anna')).toBe(true);
    expect(nelLuogo(p, { tipo: 'private' }, 'luca')).toBe(true);
    expect(nelLuogo(p, { tipo: 'personale', percorso: 'A' }, 'luca')).toBe(true);
    expect(nelLuogo(p, { tipo: 'materia', id: null }, 'luca')).toBe(false);
    const attesa = voceClasse(classe({ can_review: true, draft: { title: 'Nuovo', body: '', tag_id: 't', folder_id: null, status: 'pending', comment: null } }), 'rap');
    expect(nelLuogo(attesa, { tipo: 'approvare' }, 'rap')).toBe(true);
    expect(attesa.titolo).toBe('Limiti');
  });

  it('costruisce gli alberi', () => {
    expect(pulisciPercorso(' Analisi / / Limiti ')).toBe('Analisi/Limiti');
    expect(alberoPersonale([mia('B'), mia('A/x'), mia('A'), mia('')]).map((r) => `${r.livello}:${r.percorso}:${r.quante}`)).toEqual(['0:A:2', '1:A/x:1', '0:B:1']);
    const f = (id: string, parent_id: string | null): CartellaNote => ({ id, group_id: 'g', tag_id: 't', parent_id, name: id });
    expect(alberoCartelle([f('a', null), f('b', null), f('c', 'a')], 't').map((x) => `${x.id}${x.livello}`)).toEqual(['a0', 'c1', 'b0']);
  });

  it('cerca nel titolo e nel testo, senza badare agli accenti', () => {
    const v = [voceClasse(classe({ title: 'Città' }), 'x')];
    expect(trova(v, 'citta EPSILON')).toHaveLength(1);
    expect(trova(v, 'delta')).toHaveLength(0);
  });
});
