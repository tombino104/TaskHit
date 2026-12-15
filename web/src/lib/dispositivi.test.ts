import { describe, expect, it, vi } from 'vitest';
import { descrivi, nomeDispositivo } from './dispositivi';
import { concilia, daInviare, filtriScelti, inAttesa, inviate, prossimiScelti, ricordaFiltri, ricordaProssimi, ricordaSotto, scordaFiltri, sottoScelto } from './preferenze';

const nome = (ua: string, extra = {}) => { const d = descrivi({ ua, ...extra }); return [d.kind, nomeDispositivo(d), d.browser]; };

describe('dispositivi', () => {
  it('riconosce telefoni, tablet e computer', () => {
    expect(nome('Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) AppleWebKit/605.1.15 Version/18.5 Mobile/15E148 Safari/604.1')).toEqual(['telefono', 'iPhone', 'Safari']);
    expect(nome('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/142.0 Safari/537.36')).toEqual(['computer', 'Mac', 'Chrome']);
    expect(nome('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Safari/605.1.15', { tocco: 5 })).toEqual(['tablet', 'iPad', 'Safari']);
    expect(nome('Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/142.0 Safari/537.36 Edg/142.0')).toEqual(['computer', 'PC Windows', 'Edge']);
  });
  it('usa il modello Android quando c’è', () => {
    const chrome = 'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 Chrome/142.0 Mobile Safari/537.36';
    expect(nome(chrome)).toEqual(['telefono', 'Telefono Android', 'Chrome']);
    expect(nome(chrome, { modello: 'Pixel 9' })).toEqual(['telefono', 'Pixel 9', 'Chrome']);
    expect(nome('Mozilla/5.0 (Linux; Android 14; SM-X710 Build/UP1A) AppleWebKit/537.36 Chrome/142.0 Safari/537.36')).toEqual(['tablet', 'SM-X710', 'Chrome']);
    expect(nome('Mozilla/5.0 (Android 15; Mobile; rv:143.0) Gecko/143.0 Firefox/143.0')).toEqual(['telefono', 'Telefono Android', 'Firefox']);
  });
});

describe('scelte tra dispositivi', () => {
  it('il server vince su quello che c’era qui', () => {
    expect(concilia({ mode: 'scuro' }, {}, { mode: 'chiaro' })).toEqual({ valgono: { mode: 'scuro' }, invia: {} });
  });
  it('ciò che è stato scelto qui e non è partito vince sul server', () => {
    expect(concilia({ mode: 'scuro', theme: 'carta' }, { mode: 'chiaro' }, {})).toEqual({ valgono: { mode: 'chiaro', theme: 'carta' }, invia: { mode: 'chiaro' } });
  });
  it('il server impara quello che non sa solo da chi ha scelto', () => {
    expect(concilia({}, {}, { theme: 'lavagna', language: 'en' }).invia).toEqual({ theme: 'lavagna', language: 'en' });
    expect(concilia({}, {}, {})).toEqual({ valgono: {}, invia: {} });
  });
  it('i filtri non restano in attesa dopo l’invio, e uscendo si dimenticano', () => {
    const memoria = new Map<string, string>();
    vi.stubGlobal('localStorage', { getItem: (k: string) => memoria.get(k) ?? null, setItem: (k: string, v: string) => void memoria.set(k, v), removeItem: (k: string) => void memoria.delete(k) });
    const filters = { tipi: ['ver'], materie: [], visibilita: 'tutti' as const };
    ricordaFiltri(filters);
    daInviare({ filters, mode: 'scuro' });
    inviate({ filters });
    expect(inAttesa()).toEqual({ mode: 'scuro' });
    expect(filtriScelti()).toEqual(filters);
    daInviare({ filters });
    scordaFiltri();
    expect([filtriScelti(), inAttesa()]).toEqual([null, { mode: 'scuro' }]);
    vi.unstubAllGlobals();
  });
  it('gli eventi sotto la giornata restano dell’account: si ricorda e uscendo si dimentica', () => {
    const memoria = new Map<string, string>();
    vi.stubGlobal('localStorage', { getItem: (k: string) => memoria.get(k) ?? null, setItem: (k: string, v: string) => void memoria.set(k, v), removeItem: (k: string) => void memoria.delete(k) });
    expect(sottoScelto()).toBeNull();
    ricordaSotto(true);
    daInviare({ events_below: true, mode: 'scuro' });
    expect(sottoScelto()).toBe(true);
    scordaFiltri();
    expect([sottoScelto(), inAttesa()]).toEqual([null, { mode: 'scuro' }]);
    vi.unstubAllGlobals();
  });
  it('nascondere i giorni dopo oggi resta dell’account: si ricorda e uscendo si dimentica', () => {
    const memoria = new Map<string, string>();
    vi.stubGlobal('localStorage', { getItem: (k: string) => memoria.get(k) ?? null, setItem: (k: string, v: string) => void memoria.set(k, v), removeItem: (k: string) => void memoria.delete(k) });
    expect(prossimiScelti()).toBeNull();
    ricordaProssimi(false);
    daInviare({ upcoming: false, mode: 'scuro' });
    expect(prossimiScelti()).toBe(false);
    expect(concilia({}, inAttesa(), { upcoming: false }).invia).toEqual({ upcoming: false, mode: 'scuro' });
    scordaFiltri();
    expect([prossimiScelti(), inAttesa()]).toEqual([null, { mode: 'scuro' }]);
    vi.unstubAllGlobals();
  });
});
