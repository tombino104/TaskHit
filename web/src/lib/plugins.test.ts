import { describe, expect, it } from 'vitest';
import type { Gruppo, Meta } from './api';
import { accesoIn, gruppiPerTurni, visibile } from './plugins';

const gruppo = (id: string, kind: Gruppo['kind'], parent_id: string | null = null) => ({ id, kind, parent_id, mine: true, work: null }) as Gruppo;
const meta = (turni: boolean, classi: string[]) => ({
  groups: [gruppo('4a', 'classe'), gruppo('lab', 'gruppo', '4a'), gruppo('sciolto', 'gruppo')],
  plugins: { grafico: { instance: true, user: false, classes: ['4a'] }, turni: { instance: turni, user: true, classes: classi } },
}) as Pick<Meta, 'plugins' | 'groups'>;

describe('plugin', () => {
  it('serve che l’admin lo offra e che la classe lo accenda', () => {
    expect([accesoIn(meta(true, ['4a']), 'turni', '4a'), accesoIn(meta(false, ['4a']), 'turni', '4a'), accesoIn(meta(true, []), 'turni', '4a')]).toEqual([true, false, false]);
    expect(visibile(meta(true, ['4a']), 'grafico')).toBe(false);
  });
  it('i turni li apre solo il rappresentante, nella classe accesa e nei suoi gruppi', () => {
    expect(gruppiPerTurni({ role: 'rappresentante' }, meta(true, ['4a'])).map((g) => g.id)).toEqual(['4a', 'lab']);
    expect(gruppiPerTurni({ role: 'nerd' }, meta(true, ['4a']))).toEqual([]);
  });
  it('una copia salvata da prima tiene il grafico e non conosce i turni', () => {
    const vecchia = { groups: [], plugins: { grafico: { instance: true, user: true } } } as unknown as Meta;
    expect([visibile(vecchia, 'grafico'), visibile(vecchia, 'turni')]).toEqual([true, false]);
  });
});
