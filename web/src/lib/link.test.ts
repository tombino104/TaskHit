import { describe, expect, it } from 'vitest';
import { apribili, indirizzo, sito, testoLink } from './link';

describe('link degli eventi', () => {
  it('accetta indirizzi web, aggiungendo https se manca', () => {
    expect(indirizzo(' drive.google.com/file/d/abc ')).toBe('https://drive.google.com/file/d/abc');
    expect(indirizzo('http://esempio.it/a?b=1#c')).toBe('http://esempio.it/a?b=1#c');
  });
  it('rifiuta tutto il resto', () => {
    for (const s of ['', 'ciao', 'due parole.it', 'javascript:alert(1)', 'data:text/html,x', 'mailto:a@b.it', `https://esempio.it/${'a'.repeat(1000)}`]) expect(indirizzo(s)).toBeNull();
  });
  it('mostra il sito e non apre indirizzi che non sono web', () => {
    expect(sito('https://www.esempio.it/a')).toBe('esempio.it');
    expect(apribili([{ url: 'javascript:alert(1)', name: 'x' }, { url: 'https://esempio.it', name: null }])).toHaveLength(1);
    expect(testoLink([{ url: 'https://esempio.it', name: 'Slide' }])).toBe('Slide (https://esempio.it)');
    expect(testoLink(undefined)).toBe('—');
  });
});
