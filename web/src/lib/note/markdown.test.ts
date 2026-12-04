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
});
