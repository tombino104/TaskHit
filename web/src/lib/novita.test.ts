import { describe, expect, it } from 'vitest';
import { cosaFare, NOVITA } from './novita';

describe('novità dopo un aggiornamento', () => {
  it('si mostrano una volta, e non a chi apre l’app per la prima volta', () => {
    expect(cosaFare(false, true)).toBe('mostra');
    expect(cosaFare(false, false)).toBe('segna');
    expect(cosaFare(true, true)).toBeNull();
  });
  it('non annunciano una versione che deve ancora uscire', () => {
    const numeri = (v: string) => v.split('.').map((n) => n.padStart(4, '0')).join('.');
    expect(numeri(NOVITA.versione) <= numeri(__VERSIONE__)).toBe(true);
    expect(NOVITA.righe().length).toBeLessThanOrEqual(4);
  });
});
