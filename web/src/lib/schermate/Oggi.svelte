<script lang="ts">
  import { t } from '../i18n';
  import Icona from '../ui/Icona.svelte';
  import RigaEvento from '../ui/RigaEvento.svelte';
  import Fasce from '../ui/Fasce.svelte';
  import Sblocco from '../ui/Sblocco.svelte';
  import TurniAperti from '../ui/TurniAperti.svelte';
  import { app } from '../store.svelte';
  import { aCasa, fasce, filtra, filtriAttivi, fraseOggi, giorniACasa, perGiorno } from '../events';
  import { stato } from './vistaCalendario.svelte';
  import InvitoNotifiche from '../ui/InvitoNotifiche.svelte';
  import { chiave, giornoBreve, maiuscola, mese, nomeGiorno, numeroSettimana, settimana, dataLunga, daChiave } from '../dates';
  import { orologio } from '../orologio.svelte';

  const adesso = $derived(orologio.adesso);
  const oggi = $derived(chiave(adesso));
  const visibili = $derived(filtra(app.eventi, app.filtri));
  const giorni = $derived(perGiorno(visibili));
  const diOggi = $derived(giorni.get(oggi) ?? []);
  const casa = $derived(giorniACasa(app.eventi, app.meta));
  const LINEE = 4;
  /** Le stesse linee del mese: vacanze e stage si vedono anche quando i filtri li nascondono. */
  const linee = $derived(fasce(
    [...visibili, ...app.eventi.filter((e) => aCasa(app.meta, e) && !visibili.includes(e))], settimana(adesso).map(chiave),
  ));
  const righe = $derived(Math.min(LINEE, linee.reduce((n, f) => Math.max(n, f.riga + 1), 0)));
  const prossimi = $derived([...giorni.keys()].filter((k) => k > oggi).sort().slice(0, 2));
  const classe = $derived(app.meta?.groups.find((g) => g.mine && g.kind === 'classe')?.name);
  const testata = $derived(
    [classe ?? app.meta?.settings.instance_name, app.meta?.settings.school_year && t('A.S. {anno}', { anno: app.meta.settings.school_year })].filter(Boolean).join(' · '),
  );
</script>

<div class="schermata con-menu oggi">
  <header>
    <div class="alto">
      <span class="marchio">TaskHit</span>
      <div class="azioni">
        <a href="#/cerca" class="tondo" aria-label={t('Cerca')}><Icona nome="cerca" /></a>
        <a href="#/orario" class="tondo" aria-label={t('Orario')}><Icona nome="orologio" /></a>
      </div>
    </div>
    <div class="dato striscia">
      <span>{testata || t('Calendario')}</span>
      <span>{t('Settimana {n}', { n: numeroSettimana(adesso) })}</span>
    </div>
  </header>

  <section class="apertura">
    <h1>{maiuscola(nomeGiorno(adesso))}</h1>
    <p class="data">{adesso.getDate()} {mese(adesso)}</p>
    <p class="frase">{fraseOggi(app.eventi, app.meta, adesso)}</p>
    <!-- I filtri restano nell'account: qui si ricorda che qualcosa non si vede. -->
    {#if filtriAttivi(app.filtri, app.meta)}
      <a href="#/calendario" class="collegamento nascosti" onclick={() => (stato.filtriAperti = true)}><Icona nome="filtro" size={16} />{t('Alcuni eventi sono nascosti dai filtri')}</a>
    {/if}
  </section>

  <div class="striscia-settimana" style:--linee={righe}>
  <ul class="settimana" aria-label={t('Settimana')}>
    {#each settimana(adesso) as d, i (i)}
      {@const k = chiave(d)}
      {@const del = giorni.get(k) ?? []}
      <li>
        <a href="#/calendario/{k}" class:presente={k === oggi} class:festivo={i >= 5} class:casa={casa.has(k)} aria-current={k === oggi ? 'date' : undefined}
           aria-label="{dataLunga(d)}{del.length ? `, ${del.length === 1 ? t('1 evento') : t('{n} eventi', { n: del.length })}` : ''}">
          <span class="sigla">{giornoBreve(d).toUpperCase()}</span>
          <span class="numero">{d.getDate()}</span>
        </a>
      </li>
    {/each}
  </ul>
  {#if righe}<div class="linee"><Fasce {linee} massimo={LINEE} /></div>{/if}
  </div>

  <TurniAperti />

  <Sblocco />
  <InvitoNotifiche />

  <section aria-label={t('Oggi')} class="lista">
    <h2 class="dato occhiello"><span>{t('Oggi')}</span><span>{diOggi.length}</span></h2>
    {#each diOggi as e (e.id)}
      <RigaEvento evento={e} />
    {:else}
      <p class="vuoto">{t('Giornata libera. Nessun evento.')}</p>
    {/each}
  </section>

  {#if !diOggi.length}
    {#each prossimi as k (k)}
      <section class="lista">
        <h2 class="dato occhiello"><span>{dataLunga(daChiave(k))}</span><span>{giorni.get(k)!.length}</span></h2>
        {#each giorni.get(k)! as e (e.id)}<RigaEvento evento={e} />{/each}
      </section>
    {/each}
  {/if}
</div>

<style>
  .nascosti { gap: 8px; }
  header { display: flex; flex-direction: column; gap: 8px; }
  .alto { display: flex; align-items: center; justify-content: space-between; }
  .azioni { display: flex; align-items: center; gap: 4px; }
  .striscia { display: flex; justify-content: space-between; gap: 12px; border-top: 1px solid var(--inchiostro); border-bottom: 1px solid var(--filetto); padding: 6px 0; }
  .apertura { display: flex; flex-direction: column; gap: 6px; }
  h1 { font-size: clamp(62px, 20vw, 78px); line-height: .88; letter-spacing: -.015em; }
  .data { font-family: var(--font-titoli); font-style: italic; font-size: var(--t-4xl); line-height: 1; color: var(--inchiostro-2); }
  .frase { margin-top: 8px; color: var(--inchiostro-2); text-wrap: pretty; }
  .settimana { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); border-top: 1px solid var(--filetto); border-bottom: 1px solid var(--filetto); padding: 10px 0; margin: 0; }
  /* Le linee stanno sotto i numeri, dentro le caselle: il tocco passa sotto. */
  .striscia-settimana { position: relative; }
  .linee { position: absolute; left: 0; right: 0; top: 64px; pointer-events: none; }
  .settimana a { display: flex; flex-direction: column; align-items: center; gap: 4px; min-height: 44px; padding-bottom: calc(var(--linee) * 5px + 4px); }
  .sigla { font-family: var(--font-dati); font-size: var(--t-xs); color: var(--attenuato); }
  .numero { font-size: var(--t-l); width: 32px; height: 32px; border-radius: 50%; display: flex; align-items: center; justify-content: center; }
  .festivo { color: var(--attenuato); }
  .settimana a.casa { background: color-mix(in srgb, var(--accento) 11%, transparent); }
  /* Sul fondo tinto il grigio tenue non si legge abbastanza. */
  .settimana a.casa .sigla, .settimana a.casa:not(.presente) .numero { color: var(--inchiostro-2); }
  .presente .sigla { color: var(--inchiostro); font-weight: 500; }
  .presente .numero { background: var(--inchiostro); color: var(--sfondo); font-weight: 600; }
  .lista { display: flex; flex-direction: column; }
  h2.occhiello { padding-bottom: 4px; }
  .vuoto { padding: 18px 0; font-size: var(--t-m); color: var(--attenuato); }
  @media (min-width: 900px) { .alto { display: none; } }
</style>
