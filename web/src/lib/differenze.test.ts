import { describe, expect, it } from 'vitest';
import { applicaDifferenze, type EventoServer } from './api';

const e = (id: string, starts_at: number | null, created_at = 0, rev = 1) =>
  ({ id, rev, created_at, data: starts_at === null ? null : { starts_at } }) as unknown as EventoServer;

describe('solo ciò che è cambiato', () => {
  it('toglie, sostituisce, aggiunge e rimette in ordine', () => {
    const prima = [e('privato', null), e('a', 10), e('b', 20), e('c', 30)];
    const dopo = applicaDifferenze(prima, [e('a', 40, 0, 2), e('d', 20, 5)], ['c']);
    expect(dopo.map((x) => [x.id, x.rev])).toEqual([['privato', 1], ['b', 1], ['d', 1], ['a', 2]]);
    expect(prima).toHaveLength(4);
  });
});
