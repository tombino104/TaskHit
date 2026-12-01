// Il service worker che manda la coda ad app chiusa, eseguito con cache e rete finte.
import { beforeEach, describe, expect, it } from 'vitest';
import { accoda, codaDi, raccogliInviati, rispecchiaCoda, type InCoda } from './coda';
import sorgente from '../../public/sw-coda.js?raw';

const pubblico: InCoda = {
  id: 'a', utente: 'anna', creato: 1, privato: false, publish_at: 99,
  dati: { title: 'Verifica', description: null, tag_id: null, label_id: null, sub_kind: null, starts_at: 5, ends_at: null, alerts: [], group_id: 'g', subject_id: null },
};
const privato: InCoda = { id: 'b', utente: 'anna', creato: 2, privato: true, payload: 'x', promemoria: [3] };

describe('invio ad app chiusa', () => {
  let richieste: [string, string, any][];
  let risposta: (url: string) => Response;
  let visibile: boolean;

  beforeEach(() => {
    const memoria = new Map<string, string>();
    globalThis.localStorage = { getItem: (k: string) => memoria.get(k) ?? null, setItem: (k: string, v: string) => void memoria.set(k, v) } as Storage;
    const salvate = new Map<string, string>();
    globalThis.caches = { open: async () => ({
      match: async (k: string) => (salvate.has(k) ? new Response(salvate.get(k)) : undefined),
      put: async (k: string, r: Response) => void salvate.set(k, await r.text()),
      delete: async (k: string) => salvate.delete(k),
    }) } as unknown as CacheStorage;
    richieste = []; visibile = false;
    risposta = (url) => Response.json(url === '/api/me' ? { id: 'anna' } : { status: 'saved' });
  });

  /** Fa scattare `sync` come farebbe il browser quando torna la connessione. */
  async function sveglia(): Promise<void> {
    await rispecchiaCoda();
    const ascolta: Record<string, (e: unknown) => void> = {};
    const self = {
      addEventListener: (tipo: string, f: (e: unknown) => void) => { ascolta[tipo] = f; },
      clients: { matchAll: async () => (visibile ? [{ visibilityState: 'visible' }] : []) },
    };
    const fetch = async (url: string, o: { method: string; body?: string }) => {
      richieste.push([o.method, url, o.body && JSON.parse(o.body)]);
      return risposta(url);
    };
    new Function('self', 'caches', 'fetch', sorgente)(self, globalThis.caches, fetch);
    let attesa: Promise<void> | undefined;
    ascolta.sync!({ tag: 'th-coda', waitUntil: (p: Promise<void>) => { attesa = p; } });
    await attesa;
  }

  it('manda pubblici e privati, poi l’app li toglie dalla coda', async () => {
    accoda(pubblico); accoda(privato);
    await sveglia();
    expect(richieste.slice(1)).toEqual([
      ['POST', '/api/events', { visibility: 'public', id: 'a', data: pubblico.privato ? null : pubblico.dati, publish_at: 99 }],
      ['POST', '/api/events', { visibility: 'private', id: 'b', payload: 'x' }],
      ['PUT', '/api/events/b/reminders', { times: [3] }],
    ]);
    expect([await raccogliInviati(), codaDi('anna'), await raccogliInviati()]).toEqual([2, [], 0]);
  });

  it('con il server assente fallisce, così il browser riprova', async () => {
    accoda(privato);
    risposta = () => new Response('', { status: 502 });
    await expect(sveglia()).rejects.toThrow();
    expect([await raccogliInviati(), codaDi('anna').length]).toEqual([0, 1]);
  });

  it('non manda nulla a nome di un altro, né senza sessione, né con l’app davanti', async () => {
    accoda({ ...privato, utente: 'luca' });
    await sveglia();
    risposta = () => new Response('{}', { status: 401 });
    await sveglia();
    visibile = true;
    await sveglia();
    expect(richieste.map((r) => r[0])).toEqual(['GET', 'GET']);
  });

  it('quello rifiutato resta in coda', async () => {
    accoda(pubblico);
    risposta = (url) => (url === '/api/me' ? Response.json({ id: 'anna' }) : new Response('{"error":"no"}', { status: 403 }));
    await sveglia();
    expect([await raccogliInviati(), codaDi('anna').length]).toEqual([0, 1]);
  });
});
