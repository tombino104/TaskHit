import { describe, expect, it } from 'vitest';
import { EditorState, TextSelection, type Command } from 'prosemirror-state';
import { comandoBarra, contesto, elenco, nuovaTabella, rigaInFondo, riquadro, tasti, togliRiquadro, blocco, pulisciFormato } from './comandi';
import { leggi, scrivi } from './markdown';

/** Uno stato con il cursore in fondo al primo testo che contiene `dopo`. */
function foglio(markdown: string, dopo = ''): EditorState {
  const stato = EditorState.create({ doc: leggi(markdown), plugins: [rigaInFondo] });
  let pos = 0;
  stato.doc.descendants((x, p) => { if (!pos && x.isTextblock && x.textContent.includes(dopo)) pos = p + 1 + x.content.size; });
  return stato.apply(stato.tr.setSelection(TextSelection.create(stato.doc, pos)));
}
function fai(stato: EditorState, ...comandi: Command[]): EditorState {
  for (const c of comandi) expect(c(stato, (tr) => (stato = stato.apply(tr)))).toBe(true);
  return stato;
}
const scritto = (s: EditorState) => scrivi(s.doc).trim();
const batti = (s: EditorState, testo: string) => s.apply(s.tr.insertText(testo));

describe('comandi dell’editor', () => {
  it('cose da fare: si mettono, si tolgono, e la voce nuova nasce da fare', () => {
    const s = fai(foglio('latte'), elenco('compiti'));
    expect(scritto(s)).toBe('* [ ] latte');
    expect(contesto(s).blocco).toBe('compiti');
    expect(scritto(fai(s, elenco('compiti')))).toBe('latte');
    expect(scritto(fai(s, elenco('punti')))).toBe('* latte');
    const dopo = batti(fai(foglio('* [x] uno', 'uno'), tasti.Enter!), 'due');
    expect(scritto(dopo)).toBe('* [x] uno\n* [ ] due');
    expect(scritto(fai(foglio('* uno', 'uno'), elenco('numeri')))).toBe('1. uno');
  });

  it('tabella: si crea, Tab e Invio si muovono tra le celle e aggiungono righe', () => {
    let s = fai(foglio(''), nuovaTabella);
    expect(contesto(s).tabella).toBe(true);
    s = batti(s, 'a');
    s = batti(fai(s, tasti.Tab!), 'b');
    s = batti(fai(s, tasti.Enter!), 'd');
    expect(scritto(s)).toBe('| a | b |\n| --- | --- |\n|  | d |\n|  |  |');
    s = batti(fai(s, tasti.Enter!, tasti.Enter!), 'in fondo');
    expect(scritto(s).split('\n')).toHaveLength(5);
    expect(scritto(s)).toContain('|  | in fondo |');
    s = batti(fai(s, tasti.Tab!), 'nuova');
    expect(scritto(s)).toContain('| nuova |  |');
    // Dopo la tabella resta una riga in cui scrivere.
    expect(s.doc.lastChild!.type.name).toBe('paragraph');
  });

  it('riquadro: avvolge, dal titolo si passa al corpo, si toglie senza perdere testo', () => {
    let s = fai(foglio('il corpo'), riquadro('tip'));
    s = batti(s, 'Titolo');
    expect(scritto(s)).toBe('> [!tip] Titolo\n>\n> il corpo');
    expect(contesto(s).richiamo).toBe('tip');
    expect(scritto(fai(s, riquadro('warning')))).toContain('[!warning]');
    expect(scritto(fai(s, togliRiquadro))).toBe('Titolo\n\nil corpo');
    const vuoto = batti(fai(foglio('> [!note] solo', 'solo'), tasti.Enter!), 'dentro');
    expect(scritto(vuoto)).toBe('> [!note] solo\n>\n> dentro');
  });

  it('«/» all’inizio di una riga apre il menu dei blocchi', () => {
    expect(comandoBarra(foglio('/tab'))?.cerca).toBe('tab');
    expect(comandoBarra(foglio('a /tab'))).toBeNull();
    expect(scritto(fai(foglio('ciao'), blocco('h2')))).toBe('## ciao');
  });

  it('togliere la formattazione lascia solo il testo', () => {
    let s = foglio('## **forte** e ==giallo==', 'forte');
    s = s.apply(s.tr.setSelection(TextSelection.create(s.doc, 1, s.selection.from)));
    expect(scritto(fai(s, pulisciFormato))).toBe('forte e giallo');
  });
});
