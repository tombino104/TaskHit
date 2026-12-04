import { describe, expect, it } from 'vitest';
import { aSecondi } from './dates';
import { blocchi, inVista, oreVisibili } from './griglia';

const evento = (id: string, da: string, a: string | null) => ({
  id, starts_at: aSecondi('2026-11-30', da), ends_at: a === null ? null : aSecondi('2026-11-30', a),
});
const disposti = (...e: ReturnType<typeof evento>[]) => blocchi(e).map((b) => [b.eventi.map((x) => x.id).join('+'), b.inizio, b.fine, b.colonna, b.colonne]);

describe('griglia a ore', () => {
  it('senza fine dura un\'ora, e un evento brevissimo resta leggibile', () => {
    expect(disposti(evento('a', '08:00', null), evento('b', '11:00', '11:10'))).toEqual([['a', 480, 540, 0, 1], ['b', 660, 705, 0, 1]]);
  });
  it('gli eventi alla stessa ora si impilano, con spazio per ogni titolo', () => {
    expect(disposti(evento('a', '08:00', null), evento('b', '08:00', '10:00'))).toEqual([['a+b', 480, 600, 0, 1]]);
    expect(disposti(evento('a', '08:00', null), evento('b', '08:00', null), evento('c', '08:00', null))).toEqual([['a+b+c', 480, 558, 0, 1]]);
  });
  it('una pila lunga mostra due eventi e conta gli altri', () => {
    expect(inVista(['a', 'b', 'c'])).toEqual({ mostrati: ['a', 'b', 'c'], altri: 0 });
    expect(inVista(['a', 'b', 'c', 'd', 'e', 'f', 'g'])).toEqual({ mostrati: ['a', 'b'], altri: 5 });
    expect(disposti(...'abcdefg'.split('').map((id) => evento(id, '08:00', null)))[0]!.slice(1, 3)).toEqual([480, 558]);
  });
  it('gli eventi sovrapposti si affiancano, quelli dopo tornano a tutta larghezza', () => {
    expect(disposti(evento('a', '08:00', '10:00'), evento('b', '09:00', '11:00'), evento('c', '10:00', '11:00'), evento('d', '11:00', '12:00')))
      .toEqual([['a', 480, 600, 0, 2], ['b', 540, 660, 1, 2], ['c', 600, 660, 0, 2], ['d', 660, 720, 0, 1]]);
  });
  it('si vedono le ore di scuola, allargate per eventi e ora attuale', () => {
    expect(oreVisibili([])).toEqual({ da: 8, a: 18 });
    expect(oreVisibili([{ inizio: 7 * 60 + 30, fine: 20 * 60 + 15 }])).toEqual({ da: 7, a: 21 });
    expect(oreVisibili([], 6 * 60 + 5)).toEqual({ da: 6, a: 18 });
    expect(oreVisibili([], 23 * 60 + 59)).toEqual({ da: 8, a: 24 });
  });
});
