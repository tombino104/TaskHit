import { describe, expect, it } from 'vitest';
import { trackpad, versoFreccia } from './scorrimento';

const gesto = (conta: ReturnType<typeof trackpad>, passi: number[]) => passi.map((p) => conta.passo(p)).filter((v) => v !== 0);

describe('scorrere', () => {
  it('sul trackpad una spinta leggera non cambia pagina', () => {
    expect(gesto(trackpad(), [8, 14, 22, 30, 24, 12, 6])).toEqual([]);
  });
  it('un gesto deciso vale una volta sola, anche se la spinta ondeggia', () => {
    const conta = trackpad();
    expect(gesto(conta, [20, 60, 90, 70, 85, 60, 75, 40, 52, 20, 8])).toEqual([1]);
    conta.fermo();
    expect(gesto(conta, [-60, -80, -70])).toEqual([-1]);
  });
  it('un secondo gesto durante l’inerzia si riconosce dalla spinta che torna', () => {
    expect(gesto(trackpad(), [90, 90, 40, 15, 6, 80, 90])).toEqual([1, 1]);
  });
  it('le frecce scorrono, ma non mentre si scrive o con un tasto premuto insieme', () => {
    const tasto = (key: string, extra: object = {}) => versoFreccia({ key, altKey: false, ctrlKey: false, metaKey: false, shiftKey: false, target: null, ...extra });
    expect([tasto('ArrowLeft'), tasto('ArrowRight'), tasto('ArrowUp'), tasto('ArrowRight', { metaKey: true })]).toEqual([-1, 1, 0, 0]);
    expect(tasto('ArrowRight', { target: { closest: () => ({}) } })).toBe(0);
  });
});
