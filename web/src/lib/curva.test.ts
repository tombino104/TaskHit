import { describe, expect, it } from 'vitest';
import { curva, fascia } from './curva';

describe('curve del grafico', () => {
  it('passa per ogni punto, con tangenti orizzontali', () => {
    expect(curva([0, 2, 1], 10, 100)).toBe('M0.5 100 C1 100 1 80 1.5 80 C2 80 2 90 2.5 90');
  });
  it('la fascia va avanti sulla curva sopra e torna su quella sotto', () => {
    expect(fascia([0, 1], [2, 1], 10, 100)).toBe('M0.5 80 C1 80 1 90 1.5 90 L1.5 90 C1 90 1 100 0.5 100 Z');
  });
  it('senza colonne non c’è niente', () => {
    expect(curva([], 10, 100)).toBe('');
    expect(fascia([], [], 10, 100)).toBe('');
  });
});
