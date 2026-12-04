import { describe, expect, it } from 'vitest';
import { indirizzoSicuro, leggi, nomeFile, pulito, scrivi, testoSemplice } from './markdown';

const giro = (m: string) => scrivi(leggi(m));
const segni = (m: string) => {
  const out: string[] = [];
  leggi(m).descendants((n) => { if (n.isText && n.marks.length) out.push(`${n.text}:${n.marks.map((x) => x.type.name + (x.attrs.colore ? `=${x.attrs.colore}` : '')).sort().join(',')}`); });
  return out;
};

describe('markdown delle note', () => {
  it('legge e riscrive i segni comuni e quelli in più', () => {
    for (const m of ['# Titolo', 'un **forte** e un *corsivo*', 'testo ==giallo== qui', 'un <mark class="verde">verde</mark>', 'un <span class="rosso">rosso</span>', '~~via~~', '* uno\n* due', '> citato', '[sito](https://example.com)', '`a == b`']) {
      expect(giro(m)).toBe(m);
    }
    expect(segni('==a **b**==')).toEqual(['a :evidenzia=giallo', 'b:evidenzia=giallo,strong']);
  });

  it('non interpreta altro HTML né colori inventati', () => {
    for (const m of ['<script>alert(1)</script>', '<span class="nero">x</span>', '<mark onclick="x">y</mark>', '<img src=x onerror=alert(1)>']) {
      expect(segni(m)).toEqual([]);
      expect(testoSemplice(giro(m))).toBe(testoSemplice(m));
    }
  });

  it('il testo che somiglia a un segno resta testo', () => {
    for (const m of ['a == b == c', 'x \\==non evidenziato\\==']) expect(segni(giro(m))).toEqual([]);
    const scritto = giro('x \\==no\\==');
    expect(testoSemplice(scritto)).toBe('x ==no==');
    expect(segni(scritto)).toEqual([]);
    const etichetta = giro('\\<mark class="verde">no\\</mark>');
    expect(segni(etichetta)).toEqual([]);
  });

  it('scarica pulito: evidenziature uguali, colori via', () => {
    expect(pulito('Limiti', 'un <mark class="rosa">punto</mark> e <span class="blu">blu</span> e ==giallo=='))
      .toBe('# Limiti\n\nun ==punto== e blu e ==giallo==\n');
    expect(nomeFile('A/B: [prova]?')).toBe('A B prova.md');
  });

  it('accetta solo collegamenti innocui', () => {
    expect(indirizzoSicuro('https://a.it')).toBe(true);
    expect(indirizzoSicuro('#/nota/1')).toBe(true);
    for (const h of ['javascript:alert(1)', 'data:text/html,x', '//evil', 'file:///etc']) expect(indirizzoSicuro(h)).toBe(false);
  });

  it('legge e riscrive quello che Obsidian scrive in più', () => {
    for (const m of [
      '* [ ] da fare\n* [x] fatta',
      '| a | b |\n| --- | --- |\n| **1** | 2 |',
      '| a | b |\n| :-- | --: |\n| x \\| y |  |',
      '> [!tip] Un consiglio\n>\n> il corpo',
      '> [!warning]',
      '<u>sotto</u> H<sub>2</sub>O x<sup>2</sup>',
    ]) expect(giro(m)).toBe(m);
    expect(giro('- [ ] a')).toBe('* [ ] a');
    expect(segni('<u>a</u><sup>b</sup>')).toEqual(['a:sottolineato', 'b:apice']);
  });

  it('un riquadro ha tipo, titolo e corpo', () => {
    const r = leggi('> [!Question]- Perché?\n> perché sì').firstChild!;
    expect([r.type.name, r.attrs.tipo, r.attrs.piega, r.childCount, r.child(0).textContent, r.child(1).textContent])
      .toEqual(['richiamo', 'question', '-', 2, 'Perché?', 'perché sì']);
    expect(leggi('> [!tip]\n> > [!note] dentro\n\nfuori').childCount).toBe(2);
  });

  it('parentesi e barre scritte come testo restano testo', () => {
    for (const m of ['* \\[ \\] non è un compito', '> \\[!note\\] non è un riquadro', '\\<u>no\\</u>']) {
      const d = leggi(m);
      expect(leggi(scrivi(d)).toString()).toBe(d.toString());
      expect(segni(m)).toEqual([]);
    }
    expect(leggi('* \\[ \\] x').firstChild!.firstChild!.attrs.fatto).toBeNull();
    expect(leggi('> \\[!note\\] x').firstChild!.type.name).toBe('blockquote');
  });
});
