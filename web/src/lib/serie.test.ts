import { describe, expect, it } from 'vitest';
import { MASSIMO_DATE, dateRicorrenti, distanza } from './serie';

describe('eventi ricorrenti', () => {
  it('più giorni a settimana, estremi compresi', () => {
    // Lunedì 7 dicembre 2026 – lunedì 21: lunedì e giovedì.
    expect(dateRicorrenti('2026-12-07', '2026-12-21', [0, 3])).toEqual(['2026-12-07', '2026-12-10', '2026-12-14', '2026-12-17', '2026-12-21']);
  });
  it('parte dal primo giorno scelto, non per forza da quello indicato', () => {
    expect(dateRicorrenti('2026-12-08', '2026-12-15', [0])).toEqual(['2026-12-14']);
  });
  it('niente giorni o fine prima dell’inizio: niente date', () => {
    expect(dateRicorrenti('2026-12-07', '2026-12-21', [])).toEqual([]);
    expect(dateRicorrenti('2026-12-07', '2026-12-01', [0])).toEqual([]);
  });
  it('oltre il massimo si ferma subito', () => {
    expect(dateRicorrenti('2026-01-01', '2036-01-01', [0, 1, 2, 3, 4, 5, 6])).toHaveLength(MASSIMO_DATE + 1);
  });
  it('conta i giorni anche attraverso il cambio dell’ora', () => {
    expect(distanza('2026-03-28', '2026-03-30')).toBe(2);
    expect(distanza('2026-10-26', '2026-10-24')).toBe(-2);
  });
});
