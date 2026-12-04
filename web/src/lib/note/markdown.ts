// Le note sono markdown. Qui c'è la forma del documento che l'editor modifica, e come si legge e si riscrive.
//
// Oltre al markdown comune, quello che scrive anche Obsidian: ==evidenziato== (giallo), ~~barrato~~, tabelle,
// «- [ ]» cose da fare, riquadri «> [!tipo] Titolo», <u>, <sup>, <sub>. Poi due segni di TaskHit per i colori,
// <mark class="verde">…</mark> e <span class="rosso">…</span>. I file allegati sono «![nome](allegato:id)». Nessun altro HTML viene interpretato: resta
// testo. «Scarica .md» toglie i colori e lascia solo ==…==.
import MarkdownIt from 'markdown-it';
import { Schema, type Mark, type Node } from 'prosemirror-model';
import { defaultMarkdownParser, defaultMarkdownSerializer, MarkdownParser, MarkdownSerializer, schema as base } from 'prosemirror-markdown';
import { tableNodes } from 'prosemirror-tables';
import { nomeAllegato } from './allegati';

export const EVIDENZIATORI = ['giallo', 'verde', 'azzurro', 'rosa'] as const;
export const COLORI = ['rosso', 'blu', 'verde', 'viola'] as const;
/** I riquadri proposti; un file che ne usa altri li conserva col loro nome. */
export const RICHIAMI = ['note', 'tip', 'important', 'warning', 'question', 'example'] as const;
/** Segni scritti come etichette semplici, che anche Obsidian legge. */
const ETICHETTE = { u: 'sottolineato', sup: 'apice', sub: 'pedice' } as const;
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
  sottolineato: { parseDOM: [{ tag: 'u' }], toDOM: () => ['u', 0] },
  apice: { excludes: 'apice pedice', parseDOM: [{ tag: 'sup' }], toDOM: () => ['sup', 0] },
  pedice: { excludes: 'apice pedice', parseDOM: [{ tag: 'sub' }], toDOM: () => ['sub', 0] },
});

const compito = (v: string | null | undefined): boolean | null => (v === 'si' ? true : v === 'no' ? false : null);
const tipoRichiamo = (v: string | null | undefined): string => (v && /^[a-z-]{1,20}$/.test(v) ? v : 'note');

// Le immagini del markdown (indirizzi altrui) restano testo: nel documento entrano solo gli allegati.
const nodi = base.spec.nodes.remove('image')
  .addBefore('hard_break', 'allegato', {
    inline: true, group: 'inline', atom: true, draggable: true,
    attrs: { id: {}, nome: { default: 'file' } },
    leafText: (n: Node) => n.attrs.nome as string,
    parseDOM: [{ tag: 'span[data-allegato]', getAttrs: (d: HTMLElement) => (/^[0-9a-f]{32}$/.test(d.getAttribute('data-allegato') ?? '') ? { id: d.getAttribute('data-allegato'), nome: nomeAllegato(d.getAttribute('data-nome') ?? '') } : false) }],
    toDOM: (n: Node) => ['span', { 'data-allegato': n.attrs.id, 'data-nome': n.attrs.nome }, n.attrs.nome],
  })
  .update('heading', { ...base.spec.nodes.get('heading')!, content: 'inline*' })
  // `fatto` nullo: voce normale; altrimenti una cosa da fare, spuntata o no.
  .update('list_item', {
    ...base.spec.nodes.get('list_item')!,
    attrs: { fatto: { default: null } },
    parseDOM: [{ tag: 'li', getAttrs: (d: HTMLElement) => ({ fatto: compito(d.getAttribute('data-fatto')) }) }],
    toDOM: (n: Node) => ['li', n.attrs.fatto === null ? {} : { 'data-fatto': n.attrs.fatto ? 'si' : 'no' }, 0],
  })
  .append(tableNodes({
    tableGroup: 'block',
    // Una cella di tabella in markdown è una riga sola di testo.
    cellContent: 'inline*',
    cellAttributes: {
      allinea: {
        default: null,
        getFromDOM: (d) => (['left', 'center', 'right'].includes((d as HTMLElement).style.textAlign) ? (d as HTMLElement).style.textAlign : null),
        setDOMAttr: (v, attrs) => { if (v) attrs.style = `text-align: ${v as string}`; },
      },
    },
  }))
  .append({
    richiamo: {
      content: 'richiamo_titolo block*', group: 'block', defining: true,
      attrs: { tipo: { default: 'note' }, piega: { default: '' } },
      parseDOM: [{ tag: 'div[data-richiamo]', getAttrs: (d: HTMLElement) => ({ tipo: tipoRichiamo(d.getAttribute('data-richiamo')) }) }],
      toDOM: (n: Node) => ['div', { class: 'richiamo', 'data-richiamo': n.attrs.tipo }, 0],
    },
    richiamo_titolo: { content: 'inline*', defining: true, parseDOM: [{ tag: 'div.richiamo-titolo' }], toDOM: () => ['div', { class: 'richiamo-titolo' }, 0] },
  });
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
  const m = /^<(?:(mark|span) class="([a-z]+)"|(u|sup|sub))>/.exec(s.src.slice(s.pos, s.pos + 40));
  if (!m) return false;
  const [apre, colorato, colore = '', semplice] = m as unknown as [string, 'mark' | 'span' | undefined, string | undefined, keyof typeof ETICHETTE | undefined];
  if (colorato && !(colorato === 'mark' ? EVIDENZIATORI : COLORI as readonly string[]).includes(colore as never)) return false;
  const chiusura = `</${colorato ?? semplice}>`;
  const fine = cerca(s.src, chiusura, s.pos + apre.length, s.posMax);
  if (fine < 0) return false;
  if (silenzioso) { s.pos = fine + chiusura.length; return true; }
  racchiudi(s, semplice ? ETICHETTE[semplice] : colorato === 'mark' ? 'evidenzia' : 'colore', colore, apre.length, fine, chiusura.length);
  return true;
}

function allegato(s: StateInline, silenzioso: boolean): boolean {
  if (!s.src.startsWith('![', s.pos)) return false;
  const m = /^!\[([^\]\n]*)\]\(allegato:([0-9a-f]{32})\)/.exec(s.src.slice(s.pos, s.pos + 300));
  if (!m) return false;
  if (!silenzioso) {
    const t = s.push('allegato', 'span', 0);
    t.attrSet('id', m[2]!);
    t.attrSet('nome', nomeAllegato(m[1]!));
  }
  s.pos += m[0].length;
  return true;
}

type RegolaBlocchi = Parameters<ReturnType<typeof MarkdownIt>['core']['ruler']['before']>[2];

/** Prima di leggere il testo: riconosce le cose da fare («[ ]») e i riquadri («[!tipo] Titolo»). */
const blocchiDiObsidian: RegolaBlocchi = (stato) => {
  const t = stato.tokens;
  for (let i = 0; i + 2 < t.length; i++) {
    const primo = t[i]!;
    const testo = t[i + 2]!;
    if (t[i + 1]!.type !== 'paragraph_open' || testo.type !== 'inline') continue;
    if (primo.type === 'list_item_open') {
      const m = /^\[([ xX])\](?:[ \t]+|$)/.exec(testo.content);
      if (m) { primo.attrSet('fatto', m[1] === ' ' ? 'no' : 'si'); testo.content = testo.content.slice(m[0].length); }
    } else if (primo.type === 'blockquote_open') {
      const m = /^\[!([A-Za-z-]{1,20})\]([+-]?)[ \t]*([^\n]*)(?:\n([\s\S]*))?$/.exec(testo.content);
      if (!m) continue;
      let dentro = 0;
      for (let j = i; j < t.length; j++) {
        const tipo = t[j]!.type;
        if (tipo === 'blockquote_open' || tipo === 'richiamo_open') dentro++;
        else if ((tipo === 'blockquote_close' || tipo === 'richiamo_close') && --dentro === 0) { t[j]!.type = 'richiamo_close'; break; }
      }
      primo.type = 'richiamo_open';
      primo.attrSet('tipo', m[1]!.toLowerCase());
      primo.attrSet('piega', m[2]!);
      const riga = new stato.Token('inline', '', 0);
      riga.content = m[3]!.trim();
      riga.children = [];
      riga.map = testo.map;
      const titolo = [new stato.Token('richiamo_titolo_open', 'div', 1), riga, new stato.Token('richiamo_titolo_close', 'div', -1)];
      if (m[4]?.trim()) { testo.content = m[4]; t.splice(i + 1, 0, ...titolo); }
      else t.splice(i + 1, 3, ...titolo);
    }
  }
};

const lettore = MarkdownIt('commonmark', { html: false }).disable('image').enable(['strikethrough', 'table']);
lettore.core.ruler.before('inline', 'th_blocchi', blocchiDiObsidian);
lettore.inline.ruler.before('emphasis', 'th_uguali', uguali);
lettore.inline.ruler.before('emphasis', 'th_etichette', etichette);
lettore.inline.ruler.before('link', 'th_allegato', allegato);

const allineata = (stile: unknown): string | null => /text-align:(left|center|right)/.exec(String(stile ?? ''))?.[1] ?? null;
/** Un attributo scritto da una regola di questo file. */
const dato = (v: unknown): string | null => (typeof v === 'string' ? v : null);

const { image: _immagine, ...pezzi } = defaultMarkdownParser.tokens;
const interprete = new MarkdownParser(schema, lettore, {
  ...pezzi,
  list_item: { block: 'list_item', getAttrs: (t) => ({ fatto: compito(dato(t.attrGet('fatto'))) }) },
  table: { block: 'table' },
  thead: { ignore: true },
  tbody: { ignore: true },
  tr: { block: 'table_row' },
  th: { block: 'table_header', getAttrs: (t) => ({ allinea: allineata(t.attrGet('style')) }) },
  td: { block: 'table_cell', getAttrs: (t) => ({ allinea: allineata(t.attrGet('style')) }) },
  richiamo: { block: 'richiamo', getAttrs: (t) => ({ tipo: tipoRichiamo(dato(t.attrGet('tipo'))), piega: dato(t.attrGet('piega')) ?? '' }) },
  richiamo_titolo: { block: 'richiamo_titolo' },
  s: { mark: 'barrato' },
  allegato: { node: 'allegato', getAttrs: (t) => ({ id: dato(t.attrGet('id')), nome: dato(t.attrGet('nome')) }) },
  evidenzia: { mark: 'evidenzia', getAttrs: (t) => ({ colore: t.attrGet('colore') }) },
  colore: { mark: 'colore', getAttrs: (t) => ({ colore: t.attrGet('colore') }) },
  sottolineato: { mark: 'sottolineato' },
  apice: { mark: 'apice' },
  pedice: { mark: 'pedice' },
});

const SEPARATORI: Record<string, string> = { left: ':--', center: ':-:', right: '--:' };
/** Il testo di una cella, su una riga sola e con le «|» protette. */
function cella(c: Node): string {
  if (!c.content.size) return '';
  const riga = schema.topNodeType.create(null, schema.nodes.paragraph!.create(null, c.content));
  return scrivi(riga).replace(/\\\n|\n/g, ' ').replace(/\|/g, '\\|').trim();
}

const etichetta = (nome: string) => ({ open: `<${nome}>`, close: `</${nome}>`, mixable: true, expelEnclosingWhitespace: true });

const { image: _figura, ...blocchi } = defaultMarkdownSerializer.nodes;
const scrittore = new MarkdownSerializer({
  ...blocchi,
  allegato: (s, n) => s.write(`![${n.attrs.nome}](allegato:${n.attrs.id})`),
  list_item: (s, n) => {
    if (n.attrs.fatto !== null) s.write(n.attrs.fatto ? '[x] ' : '[ ] ');
    s.renderContent(n);
  },
  table: (s, n) => {
    n.forEach((riga, _inizio, i) => {
      const celle: Node[] = [];
      riga.forEach((c) => celle.push(c));
      if (i) s.ensureNewLine();
      s.write(`| ${celle.map(cella).join(' | ')} |`);
      if (i === 0) { s.ensureNewLine(); s.write(`| ${celle.map((c) => SEPARATORI[c.attrs.allinea as string] ?? '---').join(' | ')} |`); }
    });
    s.closeBlock(n);
  },
  richiamo: (s, n) => {
    s.wrapBlock('> ', null, n, () => {
      const titolo = n.firstChild!;
      s.write(`[!${n.attrs.tipo}]${n.attrs.piega}`);
      if (titolo.content.size) { s.write(' '); s.renderInline(titolo, false); }
      s.closeBlock(titolo);
      for (let i = 1; i < n.childCount; i++) s.render(n.child(i), n, i);
    });
  },
}, {
  ...defaultMarkdownSerializer.marks,
  barrato: { open: '~~', close: '~~', mixable: true, expelEnclosingWhitespace: true },
  evidenzia: {
    open: (_s, m) => (m.attrs.colore === 'giallo' ? '==' : `<mark class="${m.attrs.colore}">`),
    close: (_s, m) => (m.attrs.colore === 'giallo' ? '==' : '</mark>'),
    mixable: true, expelEnclosingWhitespace: true,
  },
  colore: { open: (_s, m) => `<span class="${m.attrs.colore}">`, close: '</span>', mixable: true, expelEnclosingWhitespace: true },
  sottolineato: etichetta('u'),
  apice: etichetta('sup'),
  pedice: etichetta('sub'),
}, {
  // Un «==» o un «<mark» scritti come testo non devono diventare segni.
  escapeExtraCharacters: /=(?==)|<(?=\/?(?:mark|span|u|sup|sub)\b)/g,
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
  try { const d = leggi(markdown); return d.textBetween(0, d.content.size, ' ', (x) => (x.type.name === 'allegato' ? (x.attrs.nome as string) : ' ')); } catch { return markdown; }
}
