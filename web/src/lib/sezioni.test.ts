import { describe, expect, it } from 'vitest';
import { MASSIMO_SEZIONI, conLeMie, conSezione } from './sezioni';

const teatro = { id: 'a', name: 'Teatro', color: '#112233' };

describe('sezioni personali', () => {
  it('si aggiungono e si rinominano senza cambiare posto', () => {
    const due = conSezione(conSezione([], teatro), { id: 'b', name: ' Inglese ', color: '#445566' });
    expect(due.map((s) => s.name)).toEqual(['Teatro', 'Inglese']);
    expect(conSezione(due, { ...teatro, name: 'Coro' }).map((s) => s.name)).toEqual(['Coro', 'Inglese']);
  });
  it('nome vuoto, doppione o troppe sezioni vengono rifiutati', () => {
    expect(() => conSezione([], { ...teatro, name: '  ' })).toThrow();
    expect(() => conSezione([teatro], { id: 'b', name: 'teatro', color: '#000000' })).toThrow();
    const piene = Array.from({ length: MASSIMO_SEZIONI }, (_, i) => ({ id: `${i}`, name: `S${i}`, color: '#000000' }));
    expect(() => conSezione(piene, teatro)).toThrow();
    expect(conSezione(piene, { ...piene[0]!, name: 'Altro nome' })).toHaveLength(MASSIMO_SEZIONI);
  });
  it('stanno dopo le materie della classe, senza doppioni a ogni giro', () => {
    const classe = [{ id: 'm', name: 'Storia', color: '#000000' }];
    const unite = conLeMie(conLeMie(classe, [teatro]), [teatro]);
    expect(unite).toEqual([...classe, { ...teatro, mia: true }]);
  });
});
