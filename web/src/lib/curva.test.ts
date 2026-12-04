import { describe, expect, it } from 'vitest';
import { curva } from './curva';

describe('linea del grafico', () => {
  it('passa dalla cima di ogni colonna, con tangenti orizzontali', () => {
    expect(curva([0, 2, 1], 10, 100)).toBe('M0.5 100 C1 100 1 80 1.5 80 C2 80 2 90 2.5 90');
  });
  it('senza colonne non c’è linea', () => expect(curva([], 10, 100)).toBe(''));
});
