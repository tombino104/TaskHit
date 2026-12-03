import { describe, expect, it } from 'vitest';
import { FERMO, passo, spinta, type Moto } from './dondolio';

describe('foglietti', () => {
  it('oscillano di poco, in entrambi i versi, e si fermano', () => {
    let m: Moto = spinta(FERMO, 600);
    let alto = 0, basso = 0, passi = 0;
    while (m !== FERMO && passi < 600) { m = passo(m, 1 / 60); alto = Math.max(alto, m.angolo); basso = Math.min(basso, m.angolo); passi++; }
    expect(m).toBe(FERMO);
    expect(alto).toBeGreaterThan(1);
    expect(alto).toBeLessThanOrEqual(3);
    expect(basso).toBeLessThan(-.5);
  });
});
