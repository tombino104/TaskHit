import { describe, expect, it } from 'vitest';
import type { Annuncio, Membro } from './api';
import { inserisciMenzione, menzionati, menzioneInCorso, pezzi, storto, suggerimenti } from './annunci';

const membri = [{ id: 'a', name: 'Anna' }, { id: 'ar', name: 'Anna Rossi' }, { id: 'n', name: 'Nicolò De Luca' }] as Membro[];

describe('menzioni', () => {
  it('evidenzia il nome più lungo e lascia il resto com’è', () => {
    expect(pezzi('Ciao @Anna Rossi e @Anna, scrivi a x@y.it', membri)).toEqual([
      { testo: 'Ciao ' }, { testo: '@Anna Rossi', chi: 'ar' }, { testo: ' e ' }, { testo: '@Anna', chi: 'a' }, { testo: ', scrivi a x@y.it' },
    ]);
    expect(menzionati('@Anna @Anna e @Ignoto', membri)).toEqual(['a']);
  });
  it('capisce cosa si sta scrivendo dopo la chiocciola', () => {
    expect(menzioneInCorso('Domani @de', 10)).toEqual({ da: 7, cerca: 'de' });
    expect(menzioneInCorso('mail@de', 7)).toBeNull();
    expect(menzioneInCorso('@de\npoi', 7)).toBeNull();
  });
  it('propone per nome o cognome, senza badare agli accenti', () => {
    expect(suggerimenti(membri, 'nicolo').map((m) => m.id)).toEqual(['n']);
    expect(suggerimenti(membri, 'de lu').map((m) => m.id)).toEqual([]);
    expect(suggerimenti(membri, 'ros').map((m) => m.id)).toEqual(['ar']);
  });
  it('completa la menzione dove si stava scrivendo', () => {
    expect(inserisciMenzione('Oggi @an poi', 5, 8, 'Anna')).toEqual({ testo: 'Oggi @Anna poi', cursore: 11 });
  });
});

describe('bacheca', () => {
  it('appende i foglietti appena storti, ognuno sempre allo stesso modo', () => {
    const gradi = ['a1', 'b2', 'c3', 'd4', 'e5', 'f6'].map(storto);
    expect(gradi.every((g) => Math.abs(g) <= .9)).toBe(true);
    expect(new Set(gradi).size).toBeGreaterThan(2);
    expect(storto('a1')).toBe(gradi[0]);
  });
});
