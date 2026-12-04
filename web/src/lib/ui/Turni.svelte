<!-- Dentro un'interrogazione a turno: le date del giro, chi c'è e il proprio posto. -->
<script lang="ts">
  import { t } from '../i18n';
  import Avatar from './Avatar.svelte';
  import { api } from '../api';
  import { app, avvisa, messaggio, sincronizza } from '../store.svelte';
  import { orologio } from '../orologio.svelte';
  import { scambia } from '../router.svelte';
  import { gruppoDi, type Evento } from '../events';
  import { daSecondi, giornoBreve, maiuscola, momento } from '../dates';

  let { evento }: { evento: Evento } = $props();
  const turni = $derived(evento.turns!);
  const adesso = $derived(orologio.adesso.getTime() / 1000);
  const aperte = $derived(evento.starts_at > adesso && (turni.closes_at === null || turni.closes_at > adesso));
  const mio = $derived(turni.mine === evento.id);
  const liberi = $derived(Math.max(0, turni.seats - turni.booked.length));
  /** Chi il rappresentante può ancora mettere in questa data. */
  const altri = $derived((gruppoDi(app.meta, evento.group_id)?.members ?? []).filter((m) => !turni.booked.some((p) => p.id === m.id)));

  let occupato = $state(false);
  let conferma = $state(false);

  async function esegui(azione: () => Promise<string | void>) {
    occupato = true;
    try { const detto = await azione(); await sincronizza(); if (detto) avvisa(detto); }
    catch (e) { avvisa(messaggio(e)); await sincronizza().catch(() => {}); }
    finally { occupato = false; conferma = false; }
  }

  function aggiungi(scelta: HTMLSelectElement) {
    const chi = scelta.value;
    scelta.value = '';
    if (chi) void esegui(async () => { await api.assegnaTurno(evento.id, chi, true); });
  }

  function sorteggia() {
    if (!conferma) { conferma = true; return; }
    void esegui(async () => {
      const { drawn, left } = await api.sorteggiaTurni(turni.round_id);
      return left ? t('Estratti: {n}. Senza posto: {m}.', { n: drawn, m: left }) : t('Estratti: {n}.', { n: drawn });
    });
  }

  const data = (secondi: number) => `${maiuscola(giornoBreve(daSecondi(secondi)))} ${daSecondi(secondi).getDate()}`;
</script>

<section class="turni" aria-label={t('Turni')}>
  <h2 class="dato"><span>{t('Interrogati')}</span><span>{turni.booked.length}/{turni.seats}</span></h2>

  {#if turni.dates.length > 1}
    <div class="date" role="group" aria-label={t('Date dei turni')}>
      {#each turni.dates as d (d.event_id)}
        <button type="button" class="scelta" aria-current={d.event_id === evento.id ? 'date' : undefined} onclick={() => scambia(`evento/${d.event_id}`)}>
          {data(d.starts_at)} · {d.taken}/{d.seats}{#if d.event_id === turni.mine}<span class="tu">{t('tu')}</span>{/if}
        </button>
      {/each}
    </div>
  {/if}

  <ul>
    {#each turni.booked as p (p.id)}
      <li>
        <Avatar nome={p.name} persona={p.id} size={30} />
        <span class="chi" class:io={p.id === app.utente?.id}>{p.name}{p.id === app.utente?.id ? t(' (tu)') : ''}</span>
        {#if turni.can_manage}
          <button type="button" class="collegamento" disabled={occupato || !app.online} aria-label={t('Togli {nome}', { nome: p.name })}
            onclick={() => esegui(async () => { await api.assegnaTurno(evento.id, p.id, false); })}>{t('Togli')}</button>
        {/if}
      </li>
    {/each}
    {#if liberi}<li class="libero">{liberi === 1 ? t('Un posto libero') : t('{n} posti liberi', { n: liberi })}</li>{/if}
  </ul>

  {#if !aperte}
    <p class="nota">{t('Prenotazioni chiuse.')}</p>
  {:else}
    {#if mio}
      <button type="button" class="pulsante grande" disabled={occupato || !app.online} onclick={() => esegui(async () => { await api.lasciaTurno(evento.id); })}>{t('Mi tolgo')}</button>
    {:else if liberi}
      <button type="button" class="pulsante pieno grande" disabled={occupato || !app.online} onclick={() => esegui(async () => { await api.prenotaTurno(evento.id); })}>
        {turni.mine ? t('Passo a questa data') : t('Mi offro')}
      </button>
    {:else}
      <p class="nota">{t('Posti finiti per questa data.')}</p>
    {/if}
    {#if turni.closes_at !== null}<p class="nota">{t('Si prenota fino al {quando}.', { quando: momento(turni.closes_at) })}</p>{/if}
  {/if}

  {#if turni.can_manage}
    <div class="gestione">
      <label class="campo">
        <span class="nascosto">{t('Aggiungi un nome')}</span>
        <select disabled={occupato || !app.online || !altri.length} onchange={(e) => aggiungi(e.currentTarget)}>
          <option value="">{t('Aggiungi un nome')}…</option>
          {#each altri as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
        </select>
      </label>
      {#if turni.missing.length}
        <p class="nota">{t('Senza data: {nomi}', { nomi: turni.missing.map((m) => m.name).join(', ') })}</p>
        <button type="button" class="collegamento" disabled={occupato || !app.online} onclick={sorteggia}>
          {conferma ? t('Tocca ancora per estrarre') : t('Estrai a sorte chi manca')}
        </button>
      {/if}
    </div>
  {/if}
</section>

<style>
  .turni { display: flex; flex-direction: column; gap: 12px; padding: 14px 0 18px; border-top: 1px solid var(--inchiostro); border-bottom: 1px solid var(--filetto); }
  h2 { display: flex; justify-content: space-between; }
  .date { display: flex; gap: 6px; overflow-x: auto; scrollbar-width: none; padding: 2px; margin: 0 -2px; touch-action: pan-x; }
  .date .scelta { flex: none; min-height: 36px; font-size: var(--t-s); }
  .date .scelta[aria-current] { background: var(--inchiostro); border-color: var(--inchiostro); color: var(--sfondo); }
  .tu { margin-left: 6px; font-weight: 600; }
  ul { display: flex; flex-direction: column; gap: 8px; list-style: none; padding: 0; margin: 0; }
  li { display: flex; align-items: center; gap: 8px; min-height: 32px; }
  .chi { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .io { font-weight: 600; }
  .libero { font-size: var(--t-m); color: var(--attenuato); }
  .gestione { display: flex; flex-direction: column; align-items: flex-start; gap: 8px; padding-top: 8px; border-top: 1px dashed var(--filetto); }
  .gestione .campo { align-self: stretch; }
  .gestione .collegamento { min-height: 36px; }
</style>
