// Le note sono markdown. Qui c'è la forma del documento che l'editor modifica, e come si legge e si riscrive.
//
// Oltre al markdown comune: ==evidenziato== (giallo, come in Obsidian), ~~barrato~~, e due segni di TaskHit
// per i colori, <mark class="verde">…</mark> e <span class="rosso">…</span>. Nessun altro HTML viene
// interpretato: resta testo. «Scarica .md» toglie i colori e lascia solo ==…==.
import MarkdownIt from 'markdown-it';
import { Schema, type Mark, type Node } from 'prosemirror-model';
import { defaultMarkdownParser, defaultMarkdownSerializer, MarkdownParser, MarkdownSerializer, schema as base } from 'prosemirror-markdown';

export const EVIDENZIATORI = ['giallo', 'verde', 'azzurro', 'rosa'] as const;
export const COLORI = ['rosso', 'blu', 'verde', 'viola'] as const;
const valido = (lista: readonly string[], v: unknown): string => (lista.includes(v as string) ? (v as string) : lista[0]!);

/** Gli unici indirizzi che un collegamento può avere. */
export const indirizzoSicuro = (href: string): boolean => /^(https?:\/\/|mailto:|#\/)/i.test(href.trim());

const marchi = base.spec.marks.update('link', {
  ...base.spec.marks.get('link')!,
  toDOM: (m: Mark) => ['a', { href: indirizzoSicuro(m.attrs.href) ? m.attrs.href : null, title: m.attrs.title, target: '_blank', rel: 'noopener noreferrer' }, 0],
}).append({
  barrato: { parseDOM: [{ tag: 's' }, { tag: 'del' }, { tag: 'strike' }], toDOM: () => ['s', 0] },
  evidenzia: {
    attrs: { colore: { default: 'giallo' } },
    parseDOM: [{ tag: 'mark', getAttrs: (d: HTMLElement) => ({ colore: valido(EVIDENZIATORI, d.className.replace('ev-', '')) }) }],
    toDOM: (m: Mark) => ['mark', { class: `ev-${m.attrs.colore}` }, 0],
  },
  colore: {
    attrs: { colore: { default: 'rosso' } },
    parseDOM: [{ tag: 'span[data-colore]', getAttrs: (d: HTMLElement) => ({ colore: valido(COLORI, d.getAttribute('data-colore')) }) }],
    toDOM: (m: Mark) => ['span', { 'data-colore': m.attrs.colore }, 0],
  },
});

// Le immagini arriveranno con gli allegati: per ora non fanno parte del documento.
const nodi = base.spec.nodes.remove('image').update('heading', { ...base.spec.nodes.get('heading')!, content: 'inline*' });
export const schema = new Schema({ nodes: nodi, marks: marchi });

type Regola = Parameters<ReturnType<typeof MarkdownIt>['inline']['ruler']['before']>[2];
type StateInline = Parameters<Regola>[0];

/** Tratta il testo tra `inizio` e `fine` come il contenuto di un segno. */
function racchiudi(s: StateInline, tipo: string, colore: string, apre: number, fine: number, chiude: number): void {
  const aperto = s.push(`${tipo}_open`, tipo, 1);
  aperto.attrSet('colore', colore);
  const max = s.posMax;
  s.pos += apre;
  s.posMax = fine;
  s.md.inline.tokenize(s);
  s.push(`${tipo}_close`, tipo, -1);
  s.posMax = max;
  s.pos = fine + chiude;
}

/** La posizione di `chiusura`, saltando i caratteri protetti da «\» e il codice. */
function cerca(testo: string, chiusura: string, da: number, max: number): number {
  for (let i = da; i <= max - chiusura.length; i++) {
    if (testo[i] === '\\') { i++; continue; }
    if (testo[i] === '`') { const f = testo.indexOf('`', i + 1); if (f > 0 && f < max) { i = f; continue; } }
    if (testo.startsWith(chiusura, i)) return i;
  }
  return -1;
}

function uguali(s: StateInline, silenzioso: boolean): boolean {
  if (!s.src.startsWith('==', s.pos) || /[\s=]/.test(s.src[s.pos + 2] ?? ' ')) return false;
  let fine = cerca(s.src, '==', s.pos + 3, s.posMax);
  while (fine > 0 && /\s/.test(s.src[fine - 1]!)) fine = cerca(s.src, '==', fine + 2, s.posMax);
  if (fine < 0) return false;
  if (silenzioso) { s.pos = fine + 2; return true; }
  racchiudi(s, 'evidenzia', 'giallo', 2, fine, 2);
  return true;
}

function etichette(s: StateInline, silenzioso: boolean): boolean {
  if (s.src[s.pos] !== '<') return false;
  const m = /^<(mark|span) class="([a-z]+)">/.exec(s.src.slice(s.pos, s.pos + 40));
  if (!m) return false;
  const [apre, tag, colore] = m as unknown as [string, 'mark' | 'span', string];
  if (!(tag === 'mark' ? EVIDENZIATORI : COLORI as readonly string[]).includes(colore as never)) return false;
  const chiusura = `</${tag}>`;
  const fine = cerca(s.src, chiusura, s.pos + apre.length, s.posMax);
  if (fine < 0) return false;
  if (silenzioso) { s.pos = fine + chiusura.length; return true; }
  racchiudi(s, tag === 'mark' ? 'evidenzia' : 'colore', colore, apre.length, fine, chiusura.length);
  return true;
}

const lettore = MarkdownIt('commonmark', { html: false }).disable('image').enable('strikethrough');
lettore.inline.ruler.before('emphasis', 'th_uguali', uguali);
lettore.inline.ruler.before('emphasis', 'th_etichette', etichette);

const { image: _immagine, ...pezzi } = defaultMarkdownParser.tokens;
const interprete = new MarkdownParser(schema, lettore, {
  ...pezzi,
  s: { mark: 'barrato' },
  evidenzia: { mark: 'evidenzia', getAttrs: (t) => ({ colore: t.attrGet('colore') }) },
  colore: { mark: 'colore', getAttrs: (t) => ({ colore: t.attrGet('colore') }) },
});

const { image: _figura, ...blocchi } = defaultMarkdownSerializer.nodes;
const scrittore = new MarkdownSerializer(blocchi, {
  ...defaultMarkdownSerializer.marks,
  barrato: { open: '~~', close: '~~', mixable: true, expelEnclosingWhitespace: true },
  evidenzia: {
    open: (_s, m) => (m.attrs.colore === 'giallo' ? '==' : `<mark class="${m.attrs.colore}">`),
    close: (_s, m) => (m.attrs.colore === 'giallo' ? '==' : '</mark>'),
    mixable: true, expelEnclosingWhitespace: true,
  },
  colore: { open: (_s, m) => `<span class="${m.attrs.colore}">`, close: '</span>', mixable: true, expelEnclosingWhitespace: true },
}, {
  // Un «==» o un «<mark» scritti come testo non devono diventare segni.
  escapeExtraCharacters: /=(?==)|<(?=\/?(?:mark|span)\b)/g,
});

export const leggi = (markdown: string): Node => interprete.parse(markdown);
export const scrivi = (documento: Node): string => scrittore.serialize(documento, { tightLists: true });

function pulisci(n: Node): Node {
  if (n.isText) {
    const segni = n.marks.filter((m) => m.type.name !== 'colore').map((m) => (m.type.name === 'evidenzia' ? m.type.create({ colore: 'giallo' }) : m));
    return n.mark(segni);
  }
  const figli: Node[] = [];
  n.forEach((f) => figli.push(pulisci(f)));
  return n.type.create(n.attrs, figli, n.marks);
}

/** Il file da portare altrove (Obsidian): le evidenziature diventano ==testo==, i testi colorati testo normale. */
export function pulito(titolo: string, markdown: string): string {
  const corpo = scrivi(pulisci(leggi(markdown)));
  return `# ${titolo.replace(/\s+/g, ' ').trim()}\n\n${corpo}\n`;
}

export const nomeFile = (titolo: string): string => `${titolo.replace(/[\\/:*?"<>|#^[\]]+/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 80) || 'nota'}.md`;

/** Le prime parole, senza segni: per gli elenchi e la ricerca. */
export function testoSemplice(markdown: string): string {
  try { const d = leggi(markdown); return d.textBetween(0, d.content.size, ' ', ' '); } catch { return markdown; }
}
