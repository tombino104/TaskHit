import { beforeEach, describe, expect, it } from 'vitest';
import { ApiError } from './api';
import { accoda, codaDi, segnaErrore, spedisciCoda, svuotaCoda, togliDallaCoda, type InCoda } from './coda';

const voce = (id: string, utente = 'anna'): InCoda => ({ id, utente, creato: 1, privato: true, payload: 'x', promemoria: [] });
const motivo = (e: unknown) => (e as Error).message;
const ids = (utente = 'anna') => codaDi(utente).map((v) => v.id);

describe('eventi in attesa di invio', () => {
  beforeEach(() => {
    const memoria = new Map<string, string>();
    globalThis.localStorage = { getItem: (k: string) => memoria.get(k) ?? null, setItem: (k: string, v: string) => void memoria.set(k, v) } as Storage;
  });

  it('ognuno vede i suoi, e lo stesso id si sostituisce', () => {
    accoda(voce('a')); accoda(voce('b', 'luca')); accoda({ ...voce('a'), creato: 2 });
    expect([ids(), ids('luca'), codaDi('anna')[0]!.creato]).toEqual([['a'], ['b'], 2]);
    svuotaCoda('anna');
    expect([ids(), ids('luca')]).toEqual([[], ['b']]);
    togliDallaCoda('b');
    expect(ids('luca')).toEqual([]);
  });

  it('partono in ordine e spariscono dalla coda', async () => {
    accoda(voce('a')); accoda(voce('b'));
    const mandate: string[] = [];
    expect(await spedisciCoda('anna', async (v) => mandate.push(v.id), motivo)).toBe(2);
    expect([mandate, ids()]).toEqual([['a', 'b'], []]);
  });

  it('con il server assente o la sessione scaduta restano tutte, senza errori', async () => {
    for (const stato of [0, 401, 429, 500]) {
      accoda(voce('a')); accoda(voce('b'));
      let tentativi = 0;
      expect(await spedisciCoda('anna', async () => { tentativi++; throw new ApiError(stato, 'no'); }, motivo)).toBe(0);
      expect([tentativi, ids(), codaDi('anna')[0]!.errore]).toEqual([1, ['a', 'b'], undefined]);
    }
  });

  it('quella rifiutata tiene il motivo, non si ritenta e non blocca le altre', async () => {
    accoda(voce('a')); accoda(voce('b'));
    const invia = async (v: InCoda) => { if (v.id === 'a') throw new ApiError(403, 'gruppo chiuso'); };
    expect(await spedisciCoda('anna', invia, motivo)).toBe(1);
    expect(codaDi('anna')).toMatchObject([{ id: 'a', errore: 'gruppo chiuso' }]);
    expect(await spedisciCoda('anna', async () => { throw new Error('non deve partire'); }, motivo)).toBe(0);
    segnaErrore('a', undefined);
    expect(await spedisciCoda('anna', async () => {}, motivo)).toBe(1);
  });

  it('uscendo si ferma', async () => {
    accoda(voce('a'));
    expect(await spedisciCoda('anna', async () => {}, motivo, () => false)).toBe(0);
    expect(ids()).toEqual(['a']);
  });
});
