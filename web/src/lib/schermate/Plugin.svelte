<script lang="ts">
  import { frecce } from '../frecce';
  import { linguaAttiva, t } from '../i18n';
  import Grafico from '../ui/Grafico.svelte';
  import Icona from '../ui/Icona.svelte';
  import Interruttore from '../ui/Interruttore.svelte';
  import Sblocco from '../ui/Sblocco.svelte';
  import { api, type IdPlugin, type StileGrafico } from '../api';
  import { accesoIn, disponibile, visibile } from '../plugins';
  import { app, avvisa, messaggio, scegliGrafico, sincronizza } from '../store.svelte';
  import { orologio } from '../orologio.svelte';
  import { etichettaGruppo, nomeImpostazioni, parti, perGiorno, pesaNelGrafico } from '../events';
  import { chiave, dataLunga, giornoBreve, grigliaMese, mese, meseBreve, piuGiorni, settimana } from '../dates';

  type Periodo = 'prossimi' | 'settimana' | 'mese';
  let periodo = $state<Periodo>('settimana');
  let pubblici = $state(true);
  let privati = $state(true);
  let corsi = $state(true);
  const PERIODI: [Periodo, string][] = [['prossimi', t('Prossimi 7 gg')], ['settimana', t('Settimana')], ['mese', t('Mese')]];

  const DISEGNI: [StileGrafico, string][] = [['linea', t('Linea')], ['blocchi', t('Blocchi')]];

  const adesso = $derived(orologio.adesso);
  const date = $derived(
    periodo === 'prossimi' ? Array.from({ length: 7 }, (_, i) => piuGiorni(adesso, i + 1))
    : periodo === 'settimana' ? settimana(adesso)
    : grigliaMese(adesso).filter((d) => d.getMonth() === adesso.getMonth()),
  );
  const intestazione = $derived.by(() => {
    if (periodo === 'mese') return `${mese(adesso)} ${adesso.getFullYear()}`;
    const [a, b] = [date[0]!, date.at(-1)!];
    return a.getMonth() === b.getMonth() ? `${a.getDate()} – ${b.getDate()} ${meseBreve(b)}` : `${a.getDate()} ${meseBreve(a)} – ${b.getDate()} ${meseBreve(b)}`;
  });
  // Solo il carico di studio: quali tipi contano si sceglie in «Materie e tipi».
  const giorni = $derived(perGiorno(app.eventi.filter((e) => pesaNelGrafico(app.meta, e))));
  const colonne = $derived(date.map((d, i) => {
    const l = giorni.get(chiave(d)) ?? [];
    const n = parti(app.meta, l);
    return {
      etichetta: periodo === 'mese' ? (i === 0 || d.getDate() % 5 === 0 ? String(d.getDate()) : '') : giornoBreve(d).charAt(0).toUpperCase(),
      nome: linguaAttiva() === 'it' ? dataLunga(d).toLowerCase() : dataLunga(d), // in italiano i giorni a metà frase sono minuscoli
      pubblici: pubblici ? n.pubblici : 0,
      privati: privati ? n.privati : 0,
      corsi: corsi ? n.corsi : 0,
      oggi: chiave(d) === chiave(adesso),
    };
  }));
  const titolo = $derived.by(() => {
    const totali = colonne.map((c) => c.pubblici + c.privati + c.corsi);
    const somma = totali.reduce((a, b) => a + b, 0);
    if (!somma) return t('Niente in programma. Respira.');
    const pieno = colonne[totali.indexOf(Math.max(...totali))]!;
    return t(somma === 1 ? '1 evento; il giorno più pieno è {giorno}.' : '{n} eventi; il giorno più pieno è {giorno}.', { n: somma, giorno: pieno.nome });
  });

  const admin = $derived(app.utente?.role === 'admin');
  const rappresentante = $derived(app.utente?.role === 'rappresentante');
  const classi = $derived(app.meta?.groups.filter((g) => g.mine && g.kind === 'classe') ?? []);
  const ELENCO: { id: IdPlugin; nome: string; spiega: string; personale: boolean }[] = [
    { id: 'grafico', nome: t('Grafico della settimana'), spiega: t('Il carico di studio giorno per giorno. Quali tipi contano lo decide il rappresentante.'), personale: true },
    { id: 'turni', nome: t('Interrogazioni a turno'), spiega: t('Il rappresentante apre le date, la classe si prenota. Vale chi arriva prima.'), personale: false },
  ];
  async function cambia(plugin: IdPlugin, ambito: 'user' | 'class' | 'instance', attivo: boolean, classe?: string) {
    try { await api.salvaPlugin(plugin, ambito, attivo, classe); await sincronizza(); }
    catch (e) { avvisa(messaggio(e)); }
  }
</script>

<div class="schermata con-menu plugin">
  <a href="#/impostazioni" class="torna"><Icona nome="sinistra" size={20} />{nomeImpostazioni(app.utente!.role)}</a>
  <h1 class="titolo sottolineato">{t('Plugin')}</h1>

  {#if admin}
    <p class="nota">{t('Qui decidi quali plugin mettere a disposizione. Se usarli lo decidono i rappresentanti di ogni classe.')}</p>
  {:else if visibile(app.meta, 'grafico')}
    <Sblocco />
    <section aria-label={t('Grafico della settimana')} class="carta">
      <div class="testa"><span class="dato">{t('Carico di lavoro')}</span><span class="dato tenue">{intestazione}</span></div>
      <p class="frase">{titolo}</p>
      <div role="radiogroup" {@attach frecce} aria-label={t('Periodo')} class="segmenti">
        {#each PERIODI as [id, nome] (id)}
          <button type="button" role="radio" aria-checked={periodo === id} onclick={() => (periodo = id)}>{nome}</button>
        {/each}
      </div>
      <Grafico {colonne} periodo={intestazione} strette={periodo === 'mese'} blocchi={app.grafico === 'blocchi'} />
      <div role="group" aria-label={t('Mostra')} class="scelte">
        <button type="button" class="scelta contorno" aria-pressed={pubblici} onclick={() => (pubblici = !pubblici)}><i class="quadratino grande pub"></i>{t('Pubblici')}</button>
        <button type="button" class="scelta contorno" aria-pressed={privati} onclick={() => (privati = !privati)}><i class="quadratino grande priv"></i>{t('Privati')}</button>
        <button type="button" class="scelta contorno" aria-pressed={corsi} onclick={() => (corsi = !corsi)}><i class="quadratino grande cor"></i>{t('Corsi')}</button>
      </div>
    </section>
  {/if}

  <section>
    <h2 class="dato">{t('Installati')}</h2>
    {#each ELENCO as p (p.id)}
      {@const offerto = disponibile(app.meta, p.id)}
      {@const inClasse = classi.some((c) => accesoIn(app.meta, p.id, c.id))}
      <div class="plugin-uno">
        <div class="voce-plugin">
          <span class="riga"><span class="serif">{p.nome}</span><span class="mono tenue">v1.0</span></span>
          <span>{p.spiega}</span>
        </div>
        {#if admin}
          <Interruttore nome={t('Disponibile sul server')} descrizione={t('Le classi possono usarlo')} attivo={offerto} disabilitato={!app.online} onchange={(v) => cambia(p.id, 'instance', v)} />
        {:else if !offerto}
          <p class="nota">{t('L’amministratore non lo mette a disposizione.')}</p>
        {:else}
          {#if rappresentante}
            {#each classi as c (c.id)}
              <Interruttore nome={t('Attivo in {classe}', { classe: etichettaGruppo(c) })} descrizione={t('Lo decidono i rappresentanti')} attivo={accesoIn(app.meta, p.id, c.id)} disabilitato={!app.online} onchange={(v) => cambia(p.id, 'class', v, c.id)} />
            {/each}
          {:else if !inClasse}
            <p class="nota">{t('Nella tua classe è spento: lo accendono i rappresentanti.')}</p>
          {:else if !p.personale}
            <p class="nota">{t('Attivo nella tua classe.')}</p>
          {/if}
          {#if p.personale && inClasse}
            <Interruttore nome={t('Mostralo a me')} descrizione={t('Puoi nasconderlo solo per te')} attivo={app.meta?.plugins[p.id]?.user ?? true} disabilitato={!app.online} onchange={(v) => cambia(p.id, 'user', v)} />
          {/if}
          {#if p.id === 'grafico' && visibile(app.meta, 'grafico')}
            <div class="disegno">
              <span>{t('Come vuoi vederlo')}</span>
              <div role="radiogroup" {@attach frecce} aria-label={t('Come vuoi vederlo')} class="segmenti">
                {#each DISEGNI as [id, nome] (id)}
                  <button type="button" role="radio" aria-checked={app.grafico === id} onclick={() => scegliGrafico(id)}>{nome}</button>
                {/each}
              </div>
              <p class="nota">{t('Vale solo per te, su tutti i tuoi dispositivi.')}</p>
            </div>
          {/if}
        {/if}
      </div>
    {/each}
  </section>
</div>

<style>
  .plugin { gap: 16px; }
  .titolo { margin-top: -8px; }
  .carta { display: flex; flex-direction: column; gap: 12px; padding: 18px 16px 16px; background: var(--superficie); border: 1px solid var(--filetto); }
  .testa { display: flex; justify-content: space-between; align-items: baseline; gap: 8px; }
  .frase { margin-top: -6px; font-family: var(--font-titoli); font-size: var(--t-3xl); line-height: 1.05; text-wrap: balance; }
  .segmenti > * { min-height: 36px; font-size: var(--t-s); padding: 0 4px; }
  .scelta { min-height: 34px; font-size: var(--t-s); }
  .scelta[aria-pressed='false'] { border-color: var(--filetto); color: var(--attenuato); }
  .pub { background: var(--accento); }
  .priv { background: var(--attenuato); }
  .cor { background: var(--corsi); }
  section h2 { margin-bottom: 4px; }
  .voce-plugin { display: flex; flex-direction: column; gap: 2px; padding: 12px 0; border-bottom: 1px solid var(--filetto); font-size: var(--t-s); color: var(--inchiostro-2); }
  .riga { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; color: var(--inchiostro); }
  .voce-plugin .serif { font-size: var(--t-3xl); line-height: 1.1; }
  .voce-plugin .mono { font-size: var(--t-xs); }
  .plugin-uno { margin-bottom: 16px; }
  .plugin-uno .nota { padding-top: 10px; }
  .disegno { display: flex; flex-direction: column; gap: 8px; padding-top: 12px; font-size: var(--t-m); }
  .disegno .nota { padding-top: 0; }
</style>
