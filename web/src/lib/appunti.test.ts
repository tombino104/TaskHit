import { describe, expect, it } from 'vitest';
import { applica, elenco, righe } from './appunti';

describe('appunti di un evento', () => {
  it('riconosce grassetto, corsivo, sottolineato e barrato', () => {
    expect(righe('a **b** *c* __d__ ~~e~~')[0].pezzi).toEqual([
      { stile: '', testo: 'a ' }, { stile: 'b', testo: 'b' }, { stile: '', testo: ' ' }, { stile: 'i', testo: 'c' },
      { stile: '', testo: ' ' }, { stile: 'u', testo: 'd' }, { stile: '', testo: ' ' }, { stile: 's', testo: 'e' },
    ]);
  });
  it('lascia com’è ciò che non è un segno completo, anche se sembra codice', () => {
    expect(righe('2 * 3 e ** e <b>x</b>')[0].pezzi).toEqual([{ stile: '', testo: '2 * 3 e ** e <b>x</b>' }]);
  });
  it('fa l’elenco puntato', () => {
    const r = righe('- uno\ndue');
    expect(r.map((x) => x.punto)).toEqual([true, false]);
    expect(r[0].pezzi[0].testo).toBe('uno');
  });
  it('applica e toglie gli stili sulla selezione', () => {
    const a = applica('ciao mondo', 5, 10, 'b');
    expect(a).toEqual({ testo: 'ciao **mondo**', da: 7, a: 12 });
    expect(applica('ciao **mondo**', 5, 14, 'b').testo).toBe('ciao mondo');
  });
  it('mette e toglie il punto elenco', () => {
    const a = elenco('x\ny\nz', 2, 3);
    expect(a.testo).toBe('x\n- y\nz');
    expect(elenco(a.testo, 2, 5).testo).toBe('x\ny\nz');
  });
});
