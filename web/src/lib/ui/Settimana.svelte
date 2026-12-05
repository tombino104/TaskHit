<!--
  La settimana su schermo largo: una colonna per giorno, le ore a sinistra. In alto gli eventi di
  tutto il giorno o di più giorni. Oggi è cerchiato e una linea segna l'ora attuale.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { t } from '../i18n';
  import Icona from './Icona.svelte';
  import { app } from '../store.svelte';
  import { orologio } from '../orologio.svelte';
  import { aFascia, fasce, interoGiorno, materiaDi, periodo, riassunto, statoEvento, type Evento } from '../events';
  import { chiave, dataLunga, giornoBreve, ora, orario } from '../dates';
  import { blocchi, inVista, minutiDi, oreVisibili } from '../griglia';
  import { stato } from '../schermate/vistaCalendario.svelte';

  /** `giorni` raggruppa gli eventi filtrati; `lunghi` sono quelli, fra loro, disegnati come linee continue. */
  /** `sotto` sta nello stesso riquadro che scorre: chi lo rientra di `--asse` resta allineato ai giorni. */
  let { date, giorni, lunghi, sotto }: { date: Date[]; giorni: Map<string, Evento[]>; lunghi: Evento[]; sotto?: Snippet } = $props();

  /** Pixel per un'ora. */
  const ORA = 64;

  /** Senza un orario: tutto il giorno, più giorni, oppure solo la data. */
  const inAlto = (e: Evento) => aFascia(app.meta, e) || interoGiorno(e) || (e.ends_at === null && ora(e.starts_at) === '00:00');

  const chiavi = $derived(date.map(chiave));
  const interi = $derived.by(() => {
    const tutti = new Map([...lunghi, ...chiavi.flatMap((k) => giorni.get(k) ?? []).filter(inAlto)].map((e) => [e.id, e]));
    return fasce([...tutti.values()], chiavi);
  });
  const colonne = $derived(date.map((d) => ({ d, k: chiave(d), blocchi: blocchi((giorni.get(chiave(d)) ?? []).filter((e) => !inAlto(e))) })));
  const oggi = $derived(chiave(orologio.adesso));
  /** Minuti di adesso; manca se la settimana mostrata non contiene oggi. */
  const adesso = $derived(chiavi.includes(oggi) ? minutiDi(orologio.adesso) : undefined);
  const ore = $derived(oreVisibili(colonne.flatMap((c) => c.blocchi), adesso));
  const righe = $derived(Array.from({ length: ore.a - ore.da }, (_, i) => ore.da + i));
  const alto = (minuti: number) => ((minuti - ore.da * 60) / 60) * ORA;
  const dueCifre = (n: number) => String(n).padStart(2, '0');
</script>

<div class="scorrimento">
  <div class="settimana">
    <div class="riga teste">
      <span></span>
      {#each date as d, i (chiavi[i])}
        <h2 class:presente={chiavi[i] === oggi} class:festivo={i >= 5} aria-current={chiavi[i] === oggi ? 'date' : undefined}>
          <span class="dato">{giornoBreve(d)}</span><span class="grande">{d.getDate()}</span>
        </h2>
      {/each}
    </div>

    {#if interi.length}
      <div class="riga interi">
        <span class="dato nota">{t('Tutto il giorno')}</span>
        <div class="fascia-intera">
          {#each interi as f (f.evento.id)}
            <a href="#/evento/{f.evento.id}" class="scheda tinta-materia" class:inizia={f.inizia} class:finisce={f.finisce}
               class:programmato={!!f.evento.publish_at} class:in-attesa={!!f.evento.attesa}
               style="grid-column: {f.da + 1} / {f.a + 2}; grid-row: {f.riga + 1}"
               style:--materia={materiaDi(app.meta, f.evento.tag_id)?.color}
               title={[f.evento.title, periodo(f.evento), statoEvento(f.evento)].filter(Boolean).join(' · ')}>
              <span class="dato">{riassunto(app.meta, f.evento)}</span>
              <span class="nome">{f.evento.title}</span>
              {#if statoEvento(f.evento)}<span class="nascosto">{statoEvento(f.evento)}</span>{/if}
            </a>
          {/each}
        </div>
      </div>
    {/if}

    <div class="riga corpo" style:height="{righe.length * ORA}px" style:--ora="{ORA}px">
      <div class="asse" aria-hidden="true">
        {#each righe as h (h)}
          <!-- L'etichetta dell'ora lascia il posto a quella di adesso quando si toccherebbero. -->
          {#if adesso === undefined || Math.abs(adesso - h * 60) >= 15}<span class="mono" style:top="{alto(h * 60)}px">{dueCifre(h)}:00</span>{/if}
        {/each}
        {#if adesso !== undefined}<time class="mono adesso" style:top="{alto(adesso)}px">{ora(orologio.adesso.getTime() / 1000)}</time>{/if}
      </div>
      {#each colonne as c, i (c.k)}
        <section aria-label={dataLunga(c.d)} class:presente={c.k === oggi} class:festivo={i >= 5}>
          {#each c.blocchi as b (b.inizio)}
            {@const pila = inVista(b.eventi)}
            <div class="blocco" style:top="{alto(b.inizio)}px" style:height="{alto(b.fine) - alto(b.inizio) - 2}px"
                 style:left="calc({(b.colonna / b.colonne) * 100}% + 2px)" style:width="calc({100 / b.colonne}% - 4px)">
              {#each pila.mostrati as e (e.id)}
                <a href="#/evento/{e.id}" class="scheda tinta-materia" class:impilata={b.eventi.length > 1}
                   class:programmato={!!e.publish_at} class:in-attesa={!!e.attesa}
                   style:--materia={materiaDi(app.meta, e.tag_id)?.color}
                   title={[orario(e.starts_at, e.ends_at), e.title, riassunto(app.meta, e), e.privato ? t('Privato · Solo tu') : t('Pubblico'), statoEvento(e)].filter(Boolean).join(' · ')}>
                  {#if b.eventi.length === 1}
                    <span class="mono quando">{orario(e.starts_at, e.ends_at)}<Icona nome={e.privato ? 'lucchetto' : 'globo'} size={11} /></span>
                    <span class="nome">{e.title}</span>
                    <span class="dato">{riassunto(app.meta, e)}</span>
                  {:else}
                    <span class="nome">{e.title}</span><Icona nome={e.privato ? 'lucchetto' : 'globo'} size={11} />
                  {/if}
                  {#if statoEvento(e)}<span class="nascosto">{statoEvento(e)}</span>{/if}
                </a>
              {/each}
              {#if pila.altri}
                <button type="button" class="scheda impilata altri" aria-label={t('Altri {n} eventi: apri il giorno', { n: pila.altri })}
                        onclick={() => { stato.giorno = c.k; stato.vista = 'giorno'; }}>{t('+{n} altri', { n: pila.altri })}</button>
              {/if}
            </div>
          {/each}
          {#if c.k === oggi && adesso !== undefined}<span class="linea-ora" style:top="{alto(adesso)}px" aria-hidden="true"></span>{/if}
        </section>
      {/each}
    </div>
    {@render sotto?.()}
  </div>
</div>

<style>
  .scorrimento { overflow-x: auto; }
  .settimana { --asse: 64px; min-width: 820px; padding-bottom: 10px; }
  .riga { display: grid; grid-template-columns: var(--asse) repeat(7, minmax(0, 1fr)); }
  .teste { border-bottom: 1px solid var(--filetto); }
  h2 { padding: 4px 10px 10px; display: flex; align-items: center; gap: 8px; }
  h2 .dato { font-size: var(--t-xs); color: var(--attenuato); }
  .grande { min-width: 46px; height: 46px; padding: 0 4px; display: inline-flex; align-items: center; justify-content: center; border-radius: 23px; font-size: var(--t-4xl); line-height: 1; }
  .festivo .grande { color: var(--attenuato); }
  h2.presente .dato { color: var(--inchiostro); }
  h2.presente .grande { background: var(--accento); color: var(--su-accento); }

  .interi { border-bottom: 1px solid var(--filetto); }
  .nota { align-self: center; padding-right: 6px; font-size: var(--t-xs); line-height: 1.3; color: var(--attenuato); }
  .fascia-intera { grid-column: 2 / -1; display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); row-gap: 4px; padding: 6px 0; }

  .scheda { min-width: 0; display: flex; flex-direction: column; gap: 2px; padding: 5px 7px; overflow: hidden; border: 1px solid var(--filetto); border-top: 3px solid var(--materia, var(--attenuato)); }
  .scheda .dato { font-size: var(--t-xs); letter-spacing: .06em; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  /* Non ancora visibile alla classe: tratteggiato se programmato, punteggiato se deve ancora partire. */
  .scheda.in-attesa { border-style: dotted; border-color: var(--attenuato); border-top-color: var(--materia, var(--attenuato)); }
  .scheda.programmato { border-style: dashed; border-width: 1.5px; border-color: var(--inchiostro-2); border-top: 3px dashed var(--materia, var(--attenuato)); }
  .scheda.impilata.programmato { border-top: 1.5px dashed var(--inchiostro-2); border-left: 3px dashed var(--materia, var(--attenuato)); }
  .nome { font-family: var(--font-titoli); font-size: var(--t-xl); line-height: 1.05; overflow-wrap: break-word; hyphens: auto; }
  .interi .scheda { margin: 0 2px; }
  /* Un evento che continua nella settimana accanto arriva fino al bordo. */
  .interi .scheda:not(.inizia) { margin-left: 0; border-left: 0; }
  .interi .scheda:not(.finisce) { margin-right: 0; border-right: 0; }

  /* Un filetto per ogni ora. */
  .corpo { position: relative; margin-top: 8px; border-bottom: 1px solid var(--filetto);
    background: repeating-linear-gradient(to bottom, var(--filetto) 0 1px, transparent 1px var(--ora)); }
  .asse { position: relative; background: var(--sfondo); }
  .asse > * { position: absolute; right: 8px; transform: translateY(-50%); font-size: var(--t-xs); color: var(--attenuato); }
  .asse > :first-child:not(.adesso) { transform: translateY(-20%); }
  .asse .adesso { right: 4px; padding: 2px 5px; border-radius: 9px; background: var(--accento); color: var(--su-accento); }
  section { position: relative; min-width: 0; border-left: 1px solid var(--filetto); }
  section:last-child { border-right: 1px solid var(--filetto); }
  section.presente { background: color-mix(in srgb, var(--accento) 5%, transparent); }
  .blocco { position: absolute; display: flex; flex-direction: column; gap: 2px; }
  .blocco .scheda { flex: 1; min-height: 0; }
  .scheda.impilata { flex-direction: row; align-items: center; gap: 4px; padding: 0 5px; border-top-width: 1px; border-left: 3px solid var(--materia, var(--attenuato)); }
  .altri { justify-content: center; font-size: var(--t-s); font-weight: 600; background: var(--superficie); }
  .impilata .nome { flex: 1; min-width: 0; font-size: var(--t-b); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .quando { display: flex; align-items: center; gap: 4px; font-size: var(--t-xs); color: var(--inchiostro-2); white-space: nowrap; }
  .linea-ora { position: absolute; z-index: 1; left: 0; right: 0; height: 2px; margin-top: -1px; background: var(--accento); pointer-events: none; }
  .linea-ora::before { content: ''; position: absolute; left: -4px; top: -3px; width: 8px; height: 8px; border-radius: 50%; background: var(--accento); }
</style>
