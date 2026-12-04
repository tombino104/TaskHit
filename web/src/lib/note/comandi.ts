// Quello che i pulsanti e la tastiera fanno al testo di una nota. Niente schermo qui: si prova da solo.
import { chainCommands, exitCode, lift, setBlockType, wrapIn } from 'prosemirror-commands';
import { InputRule, inputRules, textblockTypeInputRule, wrappingInputRule } from 'prosemirror-inputrules';
import type { Mark, MarkType, Node, NodeType, ResolvedPos } from 'prosemirror-model';
import { liftListItem, sinkListItem, splitListItem, wrapInList } from 'prosemirror-schema-list';
import { NodeSelection, Plugin, TextSelection, type Command, type EditorState, type Transaction } from 'prosemirror-state';
import { addRowAfter, goToNextCell, selectedRect } from 'prosemirror-tables';
import { schema } from './markdown';

export const n = schema.nodes as Record<string, NodeType>;
export const m = schema.marks as Record<string, MarkType>;

/** La profondità del primo antenato di quel tipo, o -1. */
function antenato($p: ResolvedPos, ...tipi: NodeType[]): number {
  for (let d = $p.depth; d > 0; d--) if (tipi.includes($p.node(d).type)) return d;
  return -1;
}

export interface Contesto {
  blocco: string;
  segni: Set<string>;
  allegato: boolean; tabella: boolean;
  /** Il tipo del riquadro in cui si è, se si è in un riquadro. */
  richiamo: string | null;
  elenco: boolean;
}

export function contesto(stato: EditorState): Contesto {
  const { from, to, empty, $from } = stato.selection;
  const segni = new Set<string>();
  for (const [nome, tipo] of Object.entries(m)) {
    if (empty ? tipo.isInSet(stato.storedMarks ?? $from.marks()) : stato.doc.rangeHasMark(from, to, tipo)) segni.add(nome);
  }
  let blocco = $from.parent.type === n.heading ? `h${$from.parent.attrs.level}` : $from.parent.type === n.code_block ? 'codice' : 'p';
  for (let d = $from.depth; d > 0; d--) {
    const nodo = $from.node(d);
    if (nodo.type === n.list_item && nodo.attrs.fatto !== null) { blocco = 'compiti'; break; }
    if (nodo.type === n.bullet_list) { blocco = 'punti'; break; }
    if (nodo.type === n.ordered_list) { blocco = 'numeri'; break; }
    if (nodo.type === n.blockquote) { blocco = 'citazione'; break; }
  }
  const r = antenato($from, n.richiamo!);
  const allegato = stato.selection instanceof NodeSelection && stato.selection.node.type === n.allegato;
  return { blocco, segni, allegato, tabella: antenato($from, n.table!) > 0, richiamo: r > 0 ? ($from.node(r).attrs.tipo as string) : null, elenco: antenato($from, n.list_item!) > 0 };
}

/** Mette un allegato dove si sta scrivendo, su una riga sua quando si è in un paragrafo. */
export const mettiAllegato = (attrs: { id: string; nome: string }): Command => (stato, invia) => {
  const nodo = n.allegato!.create(attrs);
  let tr = stato.tr.deleteSelection();
  const $qui = tr.selection.$from;
  if (!$qui.parent.canReplaceWith($qui.index(), $qui.index(), n.allegato!)) {
    // Nel codice non entra: va nel paragrafo dopo.
    tr = tr.insert($qui.after(), n.paragraph!.create(null, nodo));
  } else {
    const paragrafo = $qui.parent.type === n.paragraph;
    if (paragrafo && $qui.parentOffset > 0) tr = tr.split(tr.selection.from);
    tr = tr.replaceSelectionWith(nodo, false);
    if (paragrafo) tr = tr.split(tr.selection.from);
  }
  invia?.(tr.scrollIntoView());
  return true;
};

// --- Elenchi e cose da fare ---

/** Le voci di elenco il cui testo è toccato dalla selezione (non quelle che le contengono soltanto). */
function voci(doc: Node, da: number, a: number): { pos: number; nodo: Node }[] {
  const out: { pos: number; nodo: Node }[] = [];
  doc.nodesBetween(da, a, (nodo, pos) => {
    if (nodo.type === n.list_item && da <= pos + 1 + nodo.firstChild!.nodeSize && a >= pos + 1) out.push({ pos, nodo });
  });
  return out;
}

function spunta(tr: Transaction, valore: (v: boolean | null) => boolean | null): Transaction {
  for (const { pos, nodo } of voci(tr.doc, tr.selection.from, tr.selection.to)) tr.setNodeMarkup(pos, undefined, { fatto: valore(nodo.attrs.fatto) });
  return tr;
}

export function elenco(tipo: 'punti' | 'numeri' | 'compiti'): Command {
  const lista = tipo === 'numeri' ? n.ordered_list! : n.bullet_list!;
  const compito = tipo === 'compiti';
  return (stato, invia) => {
    const { $from } = stato.selection;
    const d = antenato($from, n.bullet_list!, n.ordered_list!);
    if (d < 0) {
      return wrapInList(lista, { tight: true })(stato, invia && ((tr) => invia(compito ? spunta(tr, () => false) : tr)));
    }
    const toccate = voci(stato.doc, stato.selection.from, stato.selection.to);
    const giaCosi = toccate.every((v) => (v.nodo.attrs.fatto !== null) === compito) && (compito || $from.node(d).type === lista);
    if (giaCosi) return liftListItem(n.list_item!)(stato, invia);
    const tr = stato.tr;
    if (!compito && $from.node(d).type !== lista) tr.setNodeMarkup($from.before(d), lista, { tight: true });
    spunta(tr, (v) => (compito ? (v ?? false) : null));
    invia?.(tr.scrollIntoView());
    return true;
  };
}

export const rientra: Command = (stato, invia) => sinkListItem(n.list_item!)(stato, invia);
export const sporgi: Command = (stato, invia) => liftListItem(n.list_item!)(stato, invia);

/** Invio in un elenco: la voce nuova di una cosa fatta nasce da fare. */
const nuovaVoce: Command = (stato, invia) =>
  splitListItem(n.list_item!)(stato, invia && ((tr) => {
    const { $from } = tr.selection;
    const d = antenato($from, n.list_item!);
    if (d > 0 && $from.node(d).attrs.fatto === true && !$from.parent.content.size) tr.setNodeMarkup($from.before(d), undefined, { fatto: false });
    invia(tr);
  }));

// --- Tabelle ---

export const nuovaTabella: Command = (stato, invia) => {
  const { $from } = stato.selection;
  if (antenato($from, n.table!) > 0 || $from.parent.type === n.richiamo_titolo) return false;
  const riga = (tipo: NodeType) => n.table_row!.create(null, [tipo.createAndFill()!, tipo.createAndFill()!]);
  const tabella = n.table!.create(null, [riga(n.table_header!), riga(n.table_cell!), riga(n.table_cell!)]);
  const tr = stato.tr.replaceSelectionWith(tabella);
  let dove = -1;
  tr.doc.descendants((nodo, pos) => { if (dove < 0 && nodo === tabella) dove = pos; });
  if (dove >= 0) tr.setSelection(TextSelection.near(tr.doc.resolve(dove + 1)));
  invia?.(tr.scrollIntoView());
  return true;
};

/** La stessa colonna, una riga sotto; in fondo alla tabella la riga nasce. */
const sotto: Command = (stato, invia) => {
  if (antenato(stato.selection.$from, n.table!) < 0) return false;
  const qui = selectedRect(stato);
  let tr = stato.tr;
  if (qui.top + 1 >= qui.map.height) addRowAfter(stato, (t) => (tr = t));
  const inizio = qui.tableStart;
  const tabella = tr.doc.nodeAt(inizio - 1)!;
  let pos = inizio;
  for (let r = 0; r <= qui.top; r++) pos += tabella.child(r).nodeSize;
  const riga = tabella.child(qui.top + 1);
  pos += 1;
  for (let c = 0; c < Math.min(qui.left, riga.childCount - 1); c++) pos += riga.child(c).nodeSize;
  tr.setSelection(TextSelection.create(tr.doc, pos + 1 + riga.child(Math.min(qui.left, riga.childCount - 1)).content.size));
  invia?.(tr.scrollIntoView());
  return true;
};

const cellaDopo: Command = (stato, invia, vista) => {
  if (antenato(stato.selection.$from, n.table!) < 0) return false;
  if (goToNextCell(1)(stato, invia, vista)) return true;
  // Ultima cella: si aggiunge una riga e si va al suo inizio.
  const qui = selectedRect(stato);
  return addRowAfter(stato, invia && ((tr) => {
    const tabella = tr.doc.nodeAt(qui.tableStart - 1)!;
    tr.setSelection(TextSelection.near(tr.doc.resolve(qui.tableStart + tabella.content.size - tabella.lastChild!.nodeSize + 2)));
    invia(tr.scrollIntoView());
  }));
};

// --- Riquadri ---

export function riquadro(tipo: string): Command {
  return (stato, invia) => {
    const { $from, $to } = stato.selection;
    const d = antenato($from, n.richiamo!);
    if (d > 0) { invia?.(stato.tr.setNodeMarkup($from.before(d), undefined, { tipo, piega: $from.node(d).attrs.piega })); return true; }
    if (antenato($from, n.table!) > 0) return false;
    // Dentro il riquadro entrano i blocchi interi toccati dalla selezione.
    const da = $from.depth ? $from.before(1) : $from.pos;
    const a = $to.depth ? $to.after(1) : $to.pos;
    const corpo: Node[] = [];
    stato.doc.slice(da, a).content.forEach((x) => corpo.push(x));
    if (!corpo.length) corpo.push(n.paragraph!.create());
    const tr = stato.tr.replaceWith(da, a, n.richiamo!.create({ tipo }, [n.richiamo_titolo!.create(), ...corpo]));
    tr.setSelection(TextSelection.create(tr.doc, da + 2));
    invia?.(tr.scrollIntoView());
    return true;
  };
}

export const togliRiquadro: Command = (stato, invia) => {
  const { $from } = stato.selection;
  const d = antenato($from, n.richiamo!);
  if (d < 0) return false;
  const nodo = $from.node(d);
  const dentro: Node[] = [];
  nodo.forEach((x, _inizio, i) => {
    if (i) dentro.push(x);
    else if (x.content.size) dentro.push(n.paragraph!.create(null, x.content));
  });
  if (!dentro.length) dentro.push(n.paragraph!.create());
  const da = $from.before(d);
  const tr = stato.tr.replaceWith(da, da + nodo.nodeSize, dentro);
  tr.setSelection(TextSelection.near(tr.doc.resolve(da + 1)));
  invia?.(tr.scrollIntoView());
  return true;
};

/** Invio nel titolo di un riquadro porta al suo corpo. */
const dalTitolo: Command = (stato, invia) => {
  const { $from } = stato.selection;
  if ($from.parent.type !== n.richiamo_titolo) return false;
  const dopo = $from.after();
  const tr = stato.tr;
  if ($from.node(-1).childCount === 1) tr.insert(dopo, n.paragraph!.create());
  tr.setSelection(TextSelection.near(tr.doc.resolve(dopo + 1)));
  invia?.(tr.scrollIntoView());
  return true;
};
const indietroNelTitolo: Command = (stato, invia) => {
  const { $from, empty } = stato.selection;
  return empty && $from.parent.type === n.richiamo_titolo && $from.parentOffset === 0 ? togliRiquadro(stato, invia) : false;
};

// --- Blocchi e segni ---

export const linea: Command = (stato, invia) => {
  const { $from } = stato.selection;
  if (antenato($from, n.table!) > 0 || $from.parent.type === n.richiamo_titolo) return false;
  invia?.(stato.tr.replaceSelectionWith(n.horizontal_rule!.create()).scrollIntoView());
  return true;
};

/** Un blocco scelto dal menu «+» o scrivendo «/». */
export function blocco(nome: string): Command {
  switch (nome) {
    case 'p': return setBlockType(n.paragraph!);
    case 'h1': case 'h2': case 'h3': return setBlockType(n.heading!, { level: Number(nome[1]) });
    case 'codice': return setBlockType(n.code_block!);
    case 'punti': case 'numeri': case 'compiti': return elenco(nome);
    case 'citazione': return (stato, invia) => (contesto(stato).blocco === 'citazione' ? lift : wrapIn(n.blockquote!))(stato, invia);
    case 'riquadro': return riquadro('note');
    case 'tabella': return nuovaTabella;
    default: return linea;
  }
}

/** Mette il segno (cambiandone il colore se c'è già), oppure lo toglie con `attrs` nullo. */
export function segno(tipo: MarkType, attrs: Record<string, string> | null): Command {
  return (stato, invia) => {
    const { from, to, empty } = stato.selection;
    const nuovo: Mark | null = attrs ? tipo.create(attrs) : null;
    const tr = stato.tr;
    if (empty) { if (nuovo) tr.addStoredMark(nuovo); else tr.removeStoredMark(tipo); }
    else { tr.removeMark(from, to, tipo); if (nuovo) tr.addMark(from, to, nuovo); }
    invia?.(tr);
    return true;
  };
}

export const pulisciFormato: Command = (stato, invia) => {
  const { from, to, empty, $from } = stato.selection;
  const tr = stato.tr;
  if (empty) tr.setStoredMarks([]);
  else tr.removeMark(from, to);
  if ($from.parent.type === n.heading || $from.parent.type === n.code_block) tr.setBlockType(from, to, n.paragraph!);
  invia?.(tr);
  return true;
};

/** La riga che si sta scrivendo, se è un comando «/…» all'inizio di un paragrafo vuoto. */
export function comandoBarra(stato: EditorState): { cerca: string; da: number; a: number } | null {
  const { $from, empty } = stato.selection;
  if (!empty || $from.parent.type !== n.paragraph || $from.parentOffset !== $from.parent.content.size) return null;
  const trovato = /^\/([^\s/]{0,20})$/.exec($from.parent.textContent);
  return trovato ? { cerca: trovato[1]!, da: $from.start(), a: $from.pos } : null;
}

// --- Mentre si scrive ---

function segnoScritto(regola: RegExp, tipo: MarkType, attrs?: Record<string, string>): InputRule {
  return new InputRule(regola, (stato, trovato, da, a) => {
    const [tutto, prima = '', testo = ''] = trovato;
    if (stato.doc.resolve(da).parent.type.spec.code) return null;
    const inizio = da + prima.length;
    const lungo = (tutto.length - prima.length - testo.length) / 2;
    // L'ultimo carattere della chiusura è quello appena premuto: nel documento non c'è ancora.
    const tr = stato.tr.delete(inizio + lungo + testo.length, a).delete(inizio, inizio + lungo);
    return tr.addMark(inizio, inizio + testo.length, tipo.create(attrs)).removeStoredMark(tipo);
  });
}

const scrivendo = inputRules({
  rules: [
    textblockTypeInputRule(/^(#{1,3})\s$/, n.heading!, (x) => ({ level: x[1]!.length })),
    new InputRule(/^\s*\[([ xX]?)\]\s$/, (stato, trovato, da, a) => {
      const $da = stato.doc.resolve(da);
      if ($da.parent.type !== n.paragraph) return null;
      const fatto = /x/i.test(trovato[1]!);
      const tr = stato.tr.delete(da, a);
      if ($da.depth > 1 && $da.node(-1).type === n.list_item && $da.index(-1) === 0) return tr.setNodeMarkup($da.before(-1), undefined, { fatto });
      let avvolta: Transaction | undefined;
      wrapInList(n.bullet_list!, { tight: true })(stato.apply(tr), (t) => (avvolta = t));
      if (!avvolta) return null;
      for (const passo of avvolta.steps) tr.step(passo);
      tr.setSelection(TextSelection.near(tr.doc.resolve(avvolta.selection.from)));
      return spunta(tr, () => fatto);
    }),
    wrappingInputRule(/^\s*([-*])\s$/, n.bullet_list!, { tight: true }),
    wrappingInputRule(/^(\d+)\.\s$/, n.ordered_list!, (x) => ({ order: Number(x[1]), tight: true })),
    wrappingInputRule(/^\s*>\s$/, n.blockquote!),
    // «[!tip] » all'inizio di una citazione la fa diventare un riquadro.
    new InputRule(/^\[!([a-z]{1,20})\]\s$/, (stato, trovato, da, a) => {
      const $da = stato.doc.resolve(da);
      if ($da.depth < 2 || $da.node(-1).type !== n.blockquote || $da.index(-1) !== 0) return null;
      const citazione = $da.node(-1);
      const corpo: Node[] = [];
      citazione.forEach((x, _inizio, i) => corpo.push(i ? x : x.cut(a - da)));
      const inizio = $da.before(-1);
      const tr = stato.tr.replaceWith(inizio, inizio + citazione.nodeSize, n.richiamo!.create({ tipo: trovato[1] }, [n.richiamo_titolo!.create(), ...corpo]));
      return tr.setSelection(TextSelection.create(tr.doc, inizio + 2));
    }),
    textblockTypeInputRule(/^```$/, n.code_block!),
    new InputRule(/^---$/, (stato, _trovato, da) => {
      const $da = stato.doc.resolve(da);
      if ($da.parent.type !== n.paragraph || $da.depth !== 1) return null;
      const tr = stato.tr.replaceWith($da.before(), $da.after(), [n.horizontal_rule!.create(), n.paragraph!.create()]);
      return tr.setSelection(TextSelection.create(tr.doc, $da.before() + 2));
    }),
    segnoScritto(/(^|[^*])\*\*([^*\s](?:[^*]*[^*\s])?)\*\*$/, m.strong!),
    segnoScritto(/(^|[^=])==([^=\s](?:[^=]*[^=\s])?)==$/, m.evidenzia!, { colore: 'giallo' }),
    segnoScritto(/(^|[^~])~~([^~\s](?:[^~]*[^~\s])?)~~$/, m.barrato!),
    segnoScritto(/(^|[^`])`([^`]+)`$/, m.code!),
  ],
});

// --- Tasti ---

const aCapo: Command = chainCommands(sotto, dalTitolo, exitCode, (stato, invia) => {
  invia?.(stato.tr.replaceSelectionWith(n.hard_break!.create()).scrollIntoView());
  return true;
});

export const tasti: Record<string, Command> = {
  'Shift-Enter': aCapo,
  Enter: chainCommands(sotto, dalTitolo, nuovaVoce),
  Backspace: indietroNelTitolo,
  Tab: chainCommands(cellaDopo, rientra),
  'Shift-Tab': chainCommands(goToNextCell(-1), sporgi),
};

// --- In fondo al foglio ---

const CHIUSI = ['table', 'richiamo', 'code_block', 'horizontal_rule'];
export const serveRiga = (doc: Node): boolean => !!doc.lastChild && CHIUSI.includes(doc.lastChild.type.name);
/** Dopo una tabella o un riquadro resta sempre una riga in cui scrivere. */
export const rigaInFondo = new Plugin({
  appendTransaction: (_passi, _prima, stato) => (serveRiga(stato.doc) ? stato.tr.insert(stato.doc.content.size, n.paragraph!.create()) : null),
});

export const regole = scrivendo;
