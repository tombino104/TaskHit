import { describe, expect, it } from 'vitest';
import principale from '../main.ts?raw';

describe('avvio', () => {
  it('prima di caricare la lingua importa solo moduli senza testi propri', () => {
    const statici = [...principale.matchAll(/^import .*?from '(\.[^']+)'/gm)].map((m) => m[1]);
    expect(statici).toEqual(['./lib/i18n', './lib/aggiornamento', './lib/via-le-note']);
  });
});
