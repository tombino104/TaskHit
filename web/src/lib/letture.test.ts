import { describe, expect, it } from 'vitest';
import type { Notifica, Turni } from './api';
import { daLeggere } from './letture';

const voce = (id: string, event_id: string | null, extra: Partial<Notifica> = {}) => ({ id, event_id, kind: 'added', read: false, payload: {}, ...extra }) as Notifica;

describe('aprire un evento', () => {
  it('legge le sue notizie e quella del giro di turni, non le richieste da approvare', () => {
    const lista = [
      voce('sua', 'a'), voce('letta', 'a', { read: true }), voce('altra', 'z'),
      voce('richiesta', 'a', { kind: 'proposal' }), voce('giro', 'b', { payload: { turns: 2 } as Notifica['payload'] }), voce('vicina', 'b'),
    ];
    const turns = { dates: [{ event_id: 'a' }, { event_id: 'b' }] } as Turni;
    expect(daLeggere(lista, { id: 'a', turns }).map((n) => n.id)).toEqual(['sua', 'giro']);
    expect(daLeggere(lista, { id: 'a' }).map((n) => n.id)).toEqual(['sua']);
  });
});
