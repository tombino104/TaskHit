import { describe, expect, it } from 'vitest';
import { allegatiDi, cambiaRiferimento, genereDi, mimeDi, nomeAllegato, nomiUnici, riferimenti } from './allegati';
import { mettiAllegato } from './comandi';
import { leggi, pulito, scrivi, testoSemplice } from './markdown';
import { crc32, zip } from './zip';
import { EditorState, TextSelection } from 'prosemirror-state';

const A = 'a'.repeat(32), B = 'b'.repeat(32);

describe('allegati', () => {
  it('nel markdown restano come sono, anche in elenchi e tabelle', () => {
    const testo = `prima ![lavagna 2.jpg](allegato:${A}) dopo\n\n![appunti.pdf](allegato:${B})\n\n| f |\n| --- |\n| ![a.mp3](allegato:${A}) |`;
    expect(scrivi(leggi(testo)).trim()).toBe(testo);
    expect(pulito('T', testo)).toContain(`![appunti.pdf](allegato:${B})`);
    expect(testoSemplice(testo)).toContain('appunti.pdf');
    expect(riferimenti(testo)).toEqual([A, B]);
    expect(allegatiDi(testo)).toEqual([{ id: A, nome: 'lavagna 2.jpg' }, { id: B, nome: 'appunti.pdf' }]);
    expect(cambiaRiferimento(testo, A, B)).not.toContain(A);
  });

  it('un’immagine con un indirizzo qualunque non diventa un allegato', () => {
    const d = leggi('![x](https://esempio.it/a.png)');
    expect(d.firstChild!.firstChild!.type.name).toBe('text');
    expect(leggi(`![x](allegato:${'z'.repeat(32)})`).textContent).toContain('x');
  });

  it('nomi sicuri, e il tipo si decide dall’estensione', () => {
    expect(nomeAllegato('foto [1](x)|y.JPG')).toBe('foto 1 x y.JPG');
    expect(nomeAllegato('../..')).toBe('file');
    expect(nomeAllegato(`${'n'.repeat(200)}.pdf`)).toHaveLength(94);
    expect([genereDi('a.JPG'), genereDi('a.pdf'), genereDi('a.svg'), genereDi('a.html'), genereDi('senza')]).toEqual(['immagine', 'pdf', 'altro', 'altro', 'altro']);
    expect(mimeDi('pagina.html')).toBe('application/octet-stream');
    expect(nomiUnici(['a.jpg', 'A.jpg', 'a.jpg', 'b'])).toEqual(['a.jpg', 'A 2.jpg', 'a 3.jpg', 'b']);
  });

  it('inserendo un allegato resta su una riga sua', () => {
    let s = EditorState.create({ doc: leggi('uno due') });
    s = s.apply(s.tr.setSelection(TextSelection.create(s.doc, 4)));
    mettiAllegato({ id: A, nome: 'f.png' })(s, (tr) => (s = s.apply(tr)));
    expect(scrivi(s.doc).trim()).toBe(`uno\n\n![f.png](allegato:${A})\n\n due`);
  });

  it('lo zip ha l’impronta giusta e tanti file quanti gliene si danno', () => {
    expect(crc32(new TextEncoder().encode('123456789'))).toBe(0xcbf43926);
    const pezzi = zip([{ nome: 'a.md', dati: new TextEncoder().encode('ciao') }, { nome: 'allegati/è.bin', dati: new Uint8Array([1, 2, 3]) }]);
    const fine = pezzi.at(-1)!;
    expect(new DataView(fine.buffer).getUint32(0, true)).toBe(0x06054b50);
    expect(new DataView(fine.buffer).getUint16(10, true)).toBe(2);
  });
});
