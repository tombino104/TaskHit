import { describe, expect, it } from 'vitest';
import type { MessaggioChat } from './api';
import { nonLettiInChat, perGiorno, precedenti, primoNuovo, unisci } from './chat';

const m = (id: number, at = id * 60, chi = 'a', mine = false): MessaggioChat =>
  ({ id, at, mine, author: { id: chi, name: chi.toUpperCase() }, text: `m${id}`, mentions: [] });
const ids = (l: MessaggioChat[]) => l.map((x) => x.id);

describe('chat dei rappresentanti', () => {
  it('l’ultima pagina vale per il tratto che copre e tiene i più vecchi già caricati', () => {
    const prima = [m(1), m(2), m(3), m(4), m(5)];
    // Il 4 è stato eliminato, è arrivato il 6.
    expect(ids(unisci(prima, [m(3), m(5), m(6)], true))).toEqual([1, 2, 3, 5, 6]);
    // Se la pagina arriva fino all'inizio, è tutta la chat.
    expect(ids(unisci(prima, [m(2), m(6)], false))).toEqual([2, 6]);
    expect(ids(unisci(prima, [], true))).toEqual([]);
  });

  it('i messaggi in partenza restano in fondo finché non arriva la risposta', () => {
    expect(ids(unisci([m(1), m(-9)], [m(1), m(2)], false))).toEqual([1, 2, -9]);
  });

  it('i precedenti vanno in cima senza doppioni', () => {
    expect(ids(precedenti([m(3), m(4)], [m(1), m(2), m(3)]))).toEqual([1, 2, 3, 4]);
  });

  it('la riga dei nuovi cade sul primo messaggio altrui dopo l’ultimo letto', () => {
    const l = [m(1), m(2, 120, 'io', true), m(3), m(4)];
    expect(primoNuovo(l, 1)).toBe(3);
    expect(primoNuovo(l, 4)).toBeUndefined();
  });

  it('raggruppa per giorno e per autore', () => {
    const giorno = new Date(2026, 11, 10, 9).getTime() / 1000;
    const l = [m(1, giorno), m(2, giorno + 30), m(3, giorno + 60, 'b'), m(4, giorno + 60 + 600, 'b'), m(5, giorno + 86_400)];
    const g = perGiorno(l);
    expect(g.map((x) => x.voci.length)).toEqual([4, 1]);
    expect(g[0]!.voci.map((v) => [v.primo, v.ultimo])).toEqual([[true, false], [false, true], [true, true], [true, true]]);
  });

  it('somma i non letti di tutte le chat', () => {
    expect(nonLettiInChat({ chats: [{ unread: 2 }, { unread: 3 }] as never })).toBe(5);
    expect(nonLettiInChat({})).toBe(0);
  });
});
