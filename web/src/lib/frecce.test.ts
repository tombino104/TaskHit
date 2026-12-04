import { describe, expect, it } from 'vitest';
import { destinazione } from './frecce';

describe('frecce nei gruppi di scelte', () => {
  it('passano da una voce all’altra e girano ai bordi', () => {
    expect(destinazione('ArrowRight', 0, 3)).toBe(1);
    expect(destinazione('ArrowDown', 2, 3)).toBe(0);
    expect(destinazione('ArrowLeft', 0, 3)).toBe(2);
    expect(destinazione('End', 0, 3)).toBe(2);
    expect(destinazione('Home', 2, 3)).toBe(0);
  });
  it('lasciano stare gli altri tasti e ciò che non è una voce', () => {
    expect(destinazione('Tab', 0, 3)).toBeNull();
    expect(destinazione('ArrowRight', -1, 3)).toBeNull();
  });
});
