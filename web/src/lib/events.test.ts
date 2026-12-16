import { describe, expect, it } from 'vitest';
import type { Meta } from './api';
import * as D from './dates';
import { accanto, aFascia, filtriAttivi, differenze, fasce, filtra, fraseOggi, giorniDi, impegniDel, interoGiorno, orariAvvisi, periodo, quandoOrario, fraseStoria, iniziali, perGiorno, proveInSettimana, quantiGiorniDopo, righeModifiche, SENZA_FILTRI, testoAvvisi, testoSu, type Evento } from './events';
import { versoStrisciata } from './scorrimento';
import { codiceLeggibile, linkInvito } from './inviti';
import { aggiornaPreferenze, pickTheme, PREFERENZE_BASE, tipoDi } from './theme';
import type { Theme } from './api';

const meta: Meta = {
  tags: [{ id: 'mat', name: 'Matematica', color: '#E4572E' }],
  labels: [
    { id: 'ver', name: 'Verifica', subs: ['teorica'], personal: false, hidden: false, days_off: false },
    { id: 'int', name: 'Interrogazione', subs: [], personal: true, hidden: false, days_off: false },
    { id: 'vac', name: 'Vacanze', subs: [], personal: false, hidden: false, days_off: true },
  ],
  groups: [], pending: 0, settings: { instance_name: '', public_url: '', school_year: '', timezone: '' },
  plugins: { grafico: { user: true, instance: true }, turni: { user: true, instance: true } },
};
const quando = (giorno: string, ora = '08:00') => D.aSecondi(giorno, ora);
const evento = (id: string, giorno: string, extra: Partial<Evento> = {}): Evento => ({
  id, title: id, description: null, tag_id: 'mat', label_id: 'ver', sub_kind: null, starts_at: quando(giorno), ends_at: null, alerts: [],
  privato: false, rev: 1, owner_id: 'u', group_id: 'g', subject_id: null, created_at: 0, updated_at: 0,
  created_by: { id: 'u', name: 'U', role: 'admin' }, updated_by: { name: 'U', role: 'admin' }, approved_by: null, proposed: false, ...extra,
});

describe('verifiche nell\'orario', () => {
  const eventi = [
    evento('lun', '2026-12-07'), evento('mer', '2026-12-09'), evento('int', '2026-12-10', { label_id: 'int' }),
    evento('gita', '2026-12-10', { label_id: null }), evento('dopo', '2026-12-15'),
  ];
  it('segna da oggi alla fine della settimana, solo verifiche e interrogazioni', () => {
    const p = proveInSettimana(eventi, meta, D.daChiave('2026-12-08'));
    expect([...p.entries()].map(([g, l]) => [g, l.map((e) => e.id)])).toEqual([[2, ['mer']], [3, ['int']]]);
  });
  it('la domenica guarda la settimana dopo', () => {
    expect([...proveInSettimana(eventi, meta, D.daChiave('2026-12-13')).keys()]).toEqual([1]);
  });
});

describe('date', () => {
  it('programma di cinque in cinque minuti, senza perdere un orario già scelto', () => {
    expect(D.minutiScelta('05')).toEqual(['00', '05', '10', '15', '20', '25', '30', '35', '40', '45', '50', '55']);
    expect(D.minutiScelta('07')).toEqual(['00', '05', '07', '10', '15', '20', '25', '30', '35', '40', '45', '50', '55']);
  });
  it('la settimana inizia di lunedì', () => {
    expect(D.settimana(D.daChiave('2026-11-29')).map(D.chiave)[0]).toBe('2026-11-23');
    expect(D.numeroSettimana(D.daChiave('2026-11-24'))).toBe(48);
    expect(D.numeroSettimana(D.daChiave('2027-01-01'))).toBe(53);
  });
  it('la griglia del mese ha sei settimane e comprende i giorni vicini', () => {
    const g = D.grigliaMese(D.daChiave('2026-11-15')).map(D.chiave);
    expect([g.length, g[0], g[41]]).toEqual([42, '2026-10-26', '2026-12-06']);
  });
  it('cambiare mese non salta febbraio', () => {
    expect(D.chiave(D.piuMesi(D.daChiave('2027-01-31'), 1))).toBe('2027-02-28');
  });
  it('rifiuta chiavi di giorno inesistenti', () => {
    expect([D.chiaveValida('2026-11-24'), D.chiaveValida('2026-02-30'), D.chiaveValida('ciao')]).toEqual([true, false, false]);
  });
  it('scrive date in italiano', () => {
    expect(D.dataBreve(D.daChiave('2026-11-26'))).toBe('Gio 26 nov');
    expect(D.dataLunga(D.daChiave('2026-11-24'))).toBe('Martedì 24 novembre');
  });
});

describe('eventi', () => {
  const lista = [evento('b', '2026-11-26'), evento('a', '2026-11-24', { label_id: 'int', privato: true }), evento('c', '2026-11-26', { tag_id: null })];

  it('nasconde tipi, materie e visibilità tolti; liste vuote non nascondono niente', () => {
    expect(filtra(lista, SENZA_FILTRI)).toHaveLength(3);
    expect(filtra(lista, { ...SENZA_FILTRI, tipi: ['int'] }).map((e) => e.id)).toEqual(['b', 'c']);
    expect(filtra(lista, { ...SENZA_FILTRI, materie: ['mat'] }).map((e) => e.id)).toEqual(['c']);
    expect(filtra(lista, { ...SENZA_FILTRI, visibilita: 'pubblici' }).map((e) => e.id)).toEqual(['b', 'c']);
  });
  it('conta quello che si sta nascondendo, ignorando le voci che non esistono più', () => {
    const f = { tipi: ['int', 'sparito'], materie: ['mat'], visibilita: 'privati' as const };
    expect(filtriAttivi(f)).toBe(4);
    expect(filtriAttivi(f, { tags: [{ id: 'mat' }], labels: [{ id: 'int' }] } as never)).toBe(3);
    expect(filtriAttivi(SENZA_FILTRI)).toBe(0);
  });
  it('raggruppa per giorno', () => {
    expect([...perGiorno(lista)].map(([k, l]) => [k, l.length])).toEqual([['2026-11-24', 1], ['2026-11-26', 2]]);
  });
  it('riassume la giornata', () => {
    expect(fraseOggi(lista, meta, D.daChiave('2026-11-24'))).toBe('Oggi hai un impegno. Prossima verifica: b, giovedì.');
    expect(fraseOggi([], meta, D.daChiave('2026-11-24'))).toBe('Oggi non hai impegni.');
  });
  it('nomina la verifica più vicina, non il giorno con più verifiche', () => {
    const l = [evento('Storia', '2026-11-25'), evento('Mate', '2026-11-27'), evento('Latino', '2026-11-27')];
    expect(fraseOggi(l, meta, D.daChiave('2026-11-24'))).toBe('Oggi non hai impegni. Prossima verifica: Storia, domani.');
    expect(fraseOggi([evento('Fisica', '2026-12-04')], meta, D.daChiave('2026-11-24'))).toBe('Oggi non hai impegni. Prossima verifica: Fisica, venerdì 4 dicembre.');
  });
  it('dice subito se oggi ci sono verifiche', () => {
    expect(fraseOggi(lista, meta, D.daChiave('2026-11-26'))).toBe('Oggi hai due verifiche.');
  });
  it('racconta uno spostamento senza ripetere la fine se la durata non cambia', () => {
    const changes = { starts_at: [quando('2026-11-24', '10:00'), quando('2026-11-24')] as [number, number], ends_at: [quando('2026-11-24', '11:50'), quando('2026-11-24', '09:50')] as [number, number] };
    expect(righeModifiche(meta, changes).map((r) => r.campo)).toEqual(['ORA']);
    expect(fraseStoria(meta, { at: 0, kind: 'modified', changes, actor: 'Luca', approver: 'Giulia' }))
      .toBe("Luca ha spostato l'ora da 10:00 a 08:00. Approvato da Giulia.");
  });
  it('trova solo i campi diversi', () => {
    expect(differenze({ title: 'a', alerts: ['g1'], tag_id: null }, { title: 'b', alerts: ['g1'], tag_id: null })).toEqual({ title: ['a', 'b'] });
  });
  it('formatta avvisi, iniziali e codici', () => {
    expect(testoAvvisi(['sera', 'g2'])).toBe('2 giorni prima e la sera prima');
    expect([iniziali('Giulia Ferri'), iniziali('Lorenzo')]).toEqual(['GF', 'LO']);
    expect(codiceLeggibile('K7Q4BX29M')).toBe('K7Q-4BX-29M');
    expect(linkInvito('https://esempio.test/', 'K7Q4BX29M', 'http://x')).toBe('https://esempio.test/#/entra/K7Q-4BX-29M');
  });
  it('sceglie un testo leggibile sul colore della materia', () => {
    expect([testoSu('#E4572E'), testoSu('#101050'), testoSu('#F2C94C')]).toEqual(['#17171B', '#FFFFFF', '#17171B']);
  });
});

describe('temi', () => {
  const temi = ['carta', 'lavagna', 'quaderno'].map((id) => ({ id, nome: id }) as Theme);
  it('sceglie il tema e ripiega su Carta se sparisce', () => {
    expect(pickTheme(temi, { modo: 'scuro', tema: 'lavagna' })?.id).toBe('lavagna');
    expect(pickTheme(temi, { modo: 'chiaro', tema: 'cancellato' })?.id).toBe('carta');
  });
  it('la modalità decide quale versione si vede', () => {
    expect([tipoDi(PREFERENZE_BASE, false), tipoDi(PREFERENZE_BASE, true), tipoDi({ modo: 'chiaro', tema: 'carta' }, true)]).toEqual(['chiaro', 'scuro', 'chiaro']);
  });
  it('traduce le vecchie scelte (un tema di giorno e uno di sera)', () => {
    expect(aggiornaPreferenze({ modo: 'sistema', chiaro: 'carta', scuro: 'notte' })).toEqual({ modo: 'sistema', tema: 'carta' });
    expect(aggiornaPreferenze({ modo: 'sistema', chiaro: 'carta', scuro: 'lavagna' }).tema).toBe('lavagna');
    expect(aggiornaPreferenze({ modo: 'chiaro', chiaro: 'quaderno', scuro: 'lavagna' }).tema).toBe('quaderno');
    expect(aggiornaPreferenze({ modo: 'scuro', chiaro: 'quaderno', scuro: 'notte' }).tema).toBe('carta');
  });
});

describe('vacanze e stage', () => {
  const vacanze = evento('Natale', '2026-12-23', { label_id: 'vac', tag_id: null, starts_at: quando('2026-12-23', '00:00'), ends_at: quando('2027-01-06', '23:59') });
  it('un evento di più giorni compare in ognuno, e i giorni restano in ordine', () => {
    expect([giorniDi(vacanze).length, giorniDi(vacanze)[0], giorniDi(vacanze).at(-1)]).toEqual([15, '2026-12-23', '2027-01-06']);
    const g = perGiorno([evento('dopo', '2027-01-08'), vacanze, evento('prima', '2026-12-22'), evento('dentro', '2026-12-28')]);
    expect([...g.keys()]).toEqual([...g.keys()].sort());
    expect(g.get('2026-12-28')!.map((e) => e.id)).toEqual(['Natale', 'dentro']);
  });
  it('dice quando senza orari inventati', () => {
    expect([interoGiorno(vacanze), periodo(vacanze), quandoOrario(vacanze)]).toEqual([true, 'Dal 23 dic al 6 gen', 'Dal 23 dic al 6 gen']);
    const uno = { starts_at: quando('2026-12-07', '00:00'), ends_at: quando('2026-12-07', '23:59') };
    expect([periodo(uno), quandoOrario(uno)]).toEqual(['', 'Tutto il giorno']);
    expect(interoGiorno(evento('x', '2026-12-07'))).toBe(false);
  });
  it('avvisa se il giorno scelto non è libero', () => {
    const altra = evento('Limiti', '2026-12-28');
    const classe = { id: 'g', parent_id: null } as never;
    const dentro = impegniDel([vacanze, altra], meta, '2026-12-28', classe);
    expect([dentro.casa.map((e) => e.id), dentro.prove.map((e) => e.id)]).toEqual([['Natale'], ['Limiti']]);
    expect(impegniDel([vacanze, altra], meta, '2027-01-07', classe).casa).toEqual([]);
    expect(impegniDel([vacanze, altra], meta, '2026-12-28', classe, 'Limiti').prove).toEqual([]);
    expect(impegniDel([vacanze], meta, '2026-12-28', { id: 'altro', parent_id: null } as never).casa).toEqual([]);
  });
  it('in «Oggi» le vacanze non contano come impegni', () => {
    expect(fraseOggi([vacanze], meta, D.daChiave('2026-12-28'))).toBe('Oggi: Natale.');
  });
  it('gli avvisi degli eventi privati non suonano di notte', () => {
    const prima = quando('2026-11-01') - 1;
    expect(orariAvvisi(quando('2026-12-10', '08:00'), ['g1', 'sera', 'sett'], prima))
      .toEqual([quando('2026-12-03', '08:00'), quando('2026-12-09', '08:00'), quando('2026-12-09', '19:00')]);
    expect(orariAvvisi(quando('2026-12-23', '00:00'), ['g2'], prima)).toEqual([quando('2026-12-21', '07:00')]);
    expect(orariAvvisi(quando('2026-12-10'), ['g1'], quando('2026-12-09', '09:00'))).toEqual([]);
  });
});

describe('linee del calendario', () => {
  const lungo = (id: string, da: string, a: string, extra: Partial<Evento> = {}) =>
    evento(id, da, { starts_at: quando(da, '00:00'), ends_at: quando(a, '23:59'), ...extra });
  const sett = D.settimana(D.daChiave('2026-12-09')).map(D.chiave);

  it('un evento lungo, o a casa, è una linea; gli altri no', () => {
    expect(aFascia(meta, lungo('a', '2026-12-07', '2026-12-09'))).toBe(true);
    expect(aFascia(meta, evento('b', '2026-12-08', { label_id: 'vac' }))).toBe(true);
    expect(aFascia(meta, evento('c', '2026-12-08'))).toBe(false);
  });
  it('taglia ai bordi della settimana e separa quelli sovrapposti', () => {
    const linee = fasce([
      lungo('stage', '2026-12-09', '2026-12-18'),
      lungo('vacanze', '2026-12-03', '2026-12-08'),
      lungo('ponte', '2026-12-11', '2026-12-11'),
      lungo('gita', '2026-12-08', '2026-12-10'),
      lungo('fuori', '2026-12-20', '2026-12-22'),
    ], sett);
    expect(linee.map((f) => [f.evento.id, f.da, f.a, f.riga, f.inizia, f.finisce])).toEqual([
      ['vacanze', 0, 1, 0, false, true],
      ['gita', 1, 3, 1, true, true],
      ['stage', 2, 6, 0, true, false],
      ['ponte', 4, 4, 1, true, true],
    ]);
  });
  it('trova l’evento subito prima e subito dopo, fra quelli visibili', () => {
    const tutti = [evento('c', '2026-12-04'), evento('a', '2026-12-01'), evento('b', '2026-12-02', { tag_id: 'ita' }), evento('d', '2026-12-09')];
    const ids = (r: ReturnType<typeof accanto>) => [r.prima?.id, r.dopo?.id];
    expect(ids(accanto(tutti, SENZA_FILTRI, 'b'))).toEqual(['a', 'c']);
    expect(ids(accanto(tutti, SENZA_FILTRI, 'a'))).toEqual([undefined, 'b']);
    const solo = { ...SENZA_FILTRI, materie: ['ita'] };
    expect(ids(accanto(tutti, solo, 'c'))).toEqual(['a', 'd']);
    expect(ids(accanto(tutti, solo, 'b'))).toEqual(['a', 'c']); // quello aperto resta al suo posto
    expect(ids(accanto(tutti, SENZA_FILTRI, 'nessuno'))).toEqual([undefined, undefined]);
  });
  it('una strisciata vale solo se orizzontale', () => {
    expect([versoStrisciata(-80, 10), versoStrisciata(80, -10), versoStrisciata(30, 0), versoStrisciata(80, 70)]).toEqual([1, -1, 0, 0]);
  });
});

describe('giorni dopo oggi in home', () => {
  it('finché non si sceglie: sul computer si vedono, sul telefono solo se oggi è libero', () => {
    expect(quantiGiorniDopo(null, true, 2)).toBe(6);
    expect(quantiGiorniDopo(null, false, 2)).toBe(0);
    expect(quantiGiorniDopo(null, false, 0)).toBe(2);
  });
  it('la scelta vale anche sul telefono con eventi oggi (#95)', () => {
    for (const largo of [true, false]) for (const oggi of [0, 3]) {
      expect(quantiGiorniDopo(true, largo, oggi)).toBe(6);
      expect(quantiGiorniDopo(false, largo, oggi)).toBe(0);
    }
  });
});
