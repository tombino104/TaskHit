import { describe, expect, it } from 'vitest';
import type { Annuncio, Membro } from './api';
import { dividiAnnunci, inserisciMenzione, menzionati, menzioneInCorso, pezzi, suggerimenti } from './annunci';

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
  it('tiene in evidenza i recenti e quelli non letti', () => {
    const adesso = new Date('2026-11-30T12:00:00');
    const voce = (id: string, giorni: number, read: boolean) => ({ id, read, at: adesso.getTime() / 1000 - giorni * 86_400 }) as Annuncio;
    const { recenti, passati } = dividiAnnunci([voce('nuovo', 1, true), voce('vecchio', 20, true), voce('mai letto', 30, false)], adesso);
    expect([recenti.map((a) => a.id), passati.map((a) => a.id)]).toEqual([['nuovo', 'mai letto'], ['vecchio']]);
  });
});
