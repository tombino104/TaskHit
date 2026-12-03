import { describe, expect, it } from 'vitest';
import type { Evento } from './events';
import { turniAperti } from './turni';

const adesso = new Date(2026, 11, 3, 12);
const tra = (giorni: number) => adesso.getTime() / 1000 + giorni * 86_400;
const data = (id: string, giro: string, quando: number, presi: number, mine: string | null = null, closes_at: number | null = null) =>
  ({ id, starts_at: quando, turns: { round_id: giro, seats: 1, booked: Array(presi).fill({}), mine, closes_at } }) as unknown as Evento;

describe('turni aperti', () => {
  it('porta alla propria data, oppure alla prima libera; chi deve scegliere viene prima', () => {
    const giri = turniAperti([data('a', 'x', tra(1), 1, 'a'), data('b', 'y', tra(2), 1), data('c', 'y', tra(3), 0)], adesso);
    expect(giri.map((g) => [g.id, g.evento.id, !!g.mio, g.pieno])).toEqual([['y', 'c', false, false], ['x', 'a', true, true]]);
  });
  it('lascia fuori i giri chiusi, le date passate e gli eventi senza turni', () => {
    expect(turniAperti([data('a', 'x', tra(1), 0, null, tra(-1)), data('b', 'y', tra(-1), 0), { id: 'c', starts_at: tra(1) } as Evento], adesso)).toEqual([]);
  });
});
