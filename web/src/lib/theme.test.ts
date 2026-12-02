import { describe, expect, it } from 'vitest';
import { scuroAdesso, tipoDi } from './theme';

const alle = (h: number, m = 0) => new Date(2026, 0, 1, h, m);

describe('modalità a orari', () => {
  const sera = { scuroDa: '20:00', scuroFino: '07:00' };
  it('è scura a cavallo della mezzanotte', () => {
    expect(scuroAdesso(sera, alle(23))).toBe(true);
    expect(scuroAdesso(sera, alle(6, 59))).toBe(true);
    expect(scuroAdesso(sera, alle(7))).toBe(false);
    expect(scuroAdesso(sera, alle(12))).toBe(false);
    expect(scuroAdesso(sera, alle(20))).toBe(true);
  });
  it('funziona anche dentro la stessa giornata', () => {
    const pomeriggio = { scuroDa: '13:00', scuroFino: '15:30' };
    expect(scuroAdesso(pomeriggio, alle(14))).toBe(true);
    expect(scuroAdesso(pomeriggio, alle(15, 30))).toBe(false);
  });
  it('con due ore uguali resta chiaro', () => {
    expect(scuroAdesso({ scuroDa: '08:00', scuroFino: '08:00' }, alle(8))).toBe(false);
  });
  it('tipoDi segue gli orari solo nella modalità orari', () => {
    expect(tipoDi({ modo: 'orari', tema: 'carta' }, false, alle(22), sera)).toBe('scuro');
    expect(tipoDi({ modo: 'chiaro', tema: 'carta' }, true, alle(22), sera)).toBe('chiaro');
  });
});
