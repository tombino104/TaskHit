import { describe, expect, it } from 'vitest';
import { ApiError } from '../api';
import { spedisci, unisci, type Canale, type DalServer, type Magazzino, type Personale } from './archivio';

const n = (id: string, extra: Partial<Personale> = {}): Personale => ({ id, payload: id, rev: 1, sporca: false, eliminata: false, ...extra });

function finti(qui: Personale[], la: DalServer[]) {
  let voci = qui;
  const server = new Map(la.map((s) => [s.id, s]));
  const m: Magazzino = { leggi: async () => voci, cambia: async (f) => (voci = f(voci)) };
  const c: Canale = {
    salva: async (id, payload, rev) => {
      const s = server.get(id);
      if ((s?.rev ?? 0) !== rev) throw new ApiError(409, 'cambiata');
      server.set(id, { id, payload, rev: rev + 1 });
      return { rev: rev + 1 };
    },
    elimina: async (id, rev) => { if (server.get(id) && server.get(id)!.rev !== rev) throw new ApiError(409, 'cambiata'); server.delete(id); },
    elenco: async () => [...server.values()],
    copia: async (x) => ({ ...x, id: `${x.id}-copia`, rev: 0 }),
  };
  return { m, c, server, voci: () => voci };
}

describe('note personali', () => {
  it('unisce senza perdere ciò che è stato scritto qui', () => {
    const out = unisci(
      [n('uguale'), n('cambiata'), n('sporca', { sporca: true, payload: 'mia' }), n('sparita'), n('nuova', { rev: 0, sporca: true })],
      [{ id: 'uguale', payload: 'uguale', rev: 1 }, { id: 'cambiata', payload: 'v2', rev: 2 }, { id: 'sporca', payload: 'altra', rev: 2 }, { id: 'altrove', payload: 'a', rev: 1 }],
    );
    expect(out.map((x) => `${x.id}:${x.payload}`)).toEqual(['uguale:uguale', 'cambiata:v2', 'sporca:mia', 'nuova:nuova', 'altrove:a']);
  });

  it('manda nuove e modificate, ed elimina', async () => {
    const f = finti([n('a', { rev: 0, sporca: true }), n('b', { eliminata: true }), n('c', { rev: 0, eliminata: true })], [{ id: 'b', payload: 'b', rev: 1 }]);
    await spedisci(f.m, f.c, String);
    expect([...f.server.keys()]).toEqual(['a']);
    expect(f.voci()).toEqual([n('a')]);
  });

  it('cambiata su due dispositivi: restano tutte e due', async () => {
    const f = finti([n('a', { payload: 'qui', sporca: true })], [{ id: 'a', payload: 'là', rev: 2 }]);
    await spedisci(f.m, f.c, String);
    expect(f.voci().map((x) => `${x.id}:${x.payload}:${x.rev}`)).toEqual(['a:là:2', 'a-copia:qui:0']);
  });

  it('senza server tutto resta in attesa', async () => {
    const f = finti([n('a', { rev: 0, sporca: true })], []);
    f.c.salva = async () => { throw new ApiError(0, 'assente'); };
    await spedisci(f.m, f.c, String);
    expect(f.voci()[0]!.sporca).toBe(true);
    expect(f.voci()[0]!.errore).toBeUndefined();
  });
});
