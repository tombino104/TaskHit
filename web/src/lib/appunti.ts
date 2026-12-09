// Appunti di un evento: testo semplice con pochi segni.
//   **grassetto**  *corsivo*  __sottolineato__  ~~barrato~~  e «- » a inizio riga per l'elenco puntato.
// Si disegnano a pezzi (mai come HTML): quello che si scrive non può mai diventare codice.

export const MAX_APPUNTI = 4000;

export type Stile = 'b' | 'i' | 'u' | 's' | '';
export interface Pezzo { stile: Stile; testo: string }
export interface Riga { punto: boolean; pezzi: Pezzo[] }

const SEGNI: [RegExp, Stile][] = [
  [/^\*\*(?=\S)([^*]+?)\*\*/, 'b'],
  [/^__(?=\S)([^_]+?)__/, 'u'],
  [/^~~(?=\S)([^~]+?)~~/, 's'],
  [/^\*(?=\S)([^*]+?)\*/, 'i'],
];

function pezzi(riga: string): Pezzo[] {
  const fuori: Pezzo[] = [];
  let corrente = '';
  const chiudi = () => { if (corrente) { fuori.push({ stile: '', testo: corrente }); corrente = ''; } };
  for (let i = 0; i < riga.length;) {
    const resto = riga.slice(i);
    const trovato = SEGNI.map(([re, stile]) => ({ m: re.exec(resto), stile })).find((x) => x.m);
    if (trovato?.m) {
      chiudi();
      fuori.push({ stile: trovato.stile, testo: trovato.m[1] });
      i += trovato.m[0].length;
    } else { corrente += riga[i]; i++; }
  }
  chiudi();
  return fuori;
}

export function righe(testo: string): Riga[] {
  return testo.replace(/\r\n?/g, '\n').split('\n').map((r) => {
    const punto = /^[-•] /.test(r);
    return { punto, pezzi: pezzi(punto ? r.slice(2) : r) };
  });
}

/** Cosa scrivere attorno alla selezione per ogni pulsante. */
export const SEGNO: Record<Exclude<Stile, ''>, string> = { b: '**', i: '*', u: '__', s: '~~' };

/** Applica uno stile alla parte selezionata (o lo toglie se c'è già). Restituisce il nuovo testo e la nuova selezione. */
export function applica(testo: string, da: number, a: number, stile: Exclude<Stile, ''>): { testo: string; da: number; a: number } {
  const s = SEGNO[stile], n = s.length;
  const scelto = testo.slice(da, a);
  if (scelto.length >= 2 * n && scelto.startsWith(s) && scelto.endsWith(s)) {
    const dentro = scelto.slice(n, scelto.length - n);
    return { testo: testo.slice(0, da) + dentro + testo.slice(a), da, a: da + dentro.length };
  }
  return { testo: testo.slice(0, da) + s + scelto + s + testo.slice(a), da: da + n, a: a + n };
}

/** Mette o toglie il punto elenco alle righe toccate dalla selezione. */
export function elenco(testo: string, da: number, a: number): { testo: string; da: number; a: number } {
  const inizio = testo.lastIndexOf('\n', da - 1) + 1;
  const fineRiga = testo.indexOf('\n', a);
  const fine = fineRiga < 0 ? testo.length : fineRiga;
  const righe = testo.slice(inizio, fine).split('\n');
  const tutte = righe.every((r) => r.startsWith('- '));
  const nuove = righe.map((r) => (tutte ? r.slice(2) : r.startsWith('- ') ? r : `- ${r}`));
  const blocco = nuove.join('\n');
  return { testo: testo.slice(0, inizio) + blocco + testo.slice(fine), da: inizio, a: inizio + blocco.length };
}
