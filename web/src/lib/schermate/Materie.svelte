<script lang="ts">
  import { t } from '../i18n';
  // Materie e tipi di evento della classe, che gestisce il rappresentante, e le sezioni personali di ognuno.
  import Foglio from '../ui/Foglio.svelte';
  import Icona from '../ui/Icona.svelte';
  import Interruttore from '../ui/Interruttore.svelte';
  import Sblocco from '../ui/Sblocco.svelte';
  import { api } from '../api';
  import { app, avvisa, eliminaSezione, messaggio, salvaSezione, sincronizza } from '../store.svelte';

  type Voce = { genere: 'materia' | 'sezione' | 'tipo'; id: string | null; nome: string; colore: string; casa: boolean; grafico: boolean };
  let voce = $state<Voce | null>(null);
  let conferma = $state(false);
  let errore = $state('');
  let occupato = $state(false);
  const rappresentante = $derived(app.utente?.role === 'rappresentante');
  const materie = $derived(app.meta?.tags.filter((x) => !x.mia) ?? []);
  const sezioni = $derived(app.meta?.tags.filter((x) => x.mia) ?? []);
  let sblocco = $state(false);
  const tipi = $derived(app.meta?.labels.filter((x) => !x.hidden) ?? []);

  function apri(genere: Voce['genere'], x?: { id: string; name: string; color?: string; days_off?: boolean; in_chart?: boolean }) {
    if (genere === 'sezione' && !app.sbloccato) { sblocco = true; return; }
    voce = { genere, id: x?.id ?? null, nome: x?.name ?? '', colore: x?.color ?? '#2A9D8F', casa: x?.days_off ?? false, grafico: x?.in_chart ?? true };
    conferma = false; errore = '';
  }
  async function esegui(op: () => Promise<unknown>, fatto: string) {
    errore = ''; occupato = true;
    try { await op(); await sincronizza(); voce = null; avvisa(fatto); }
    catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }
  function salva(ev: SubmitEvent) {
    ev.preventDefault();
    const v = voce!;
    void esegui(() => v.genere === 'sezione' ? salvaSezione({ id: v.id, name: v.nome, color: v.colore }) : v.genere === 'materia'
      ? v.id ? api.salvaMateria(v.id, v.nome, v.colore) : api.creaMateria(v.nome, v.colore)
      : v.id ? api.salvaTipo(v.id, v.nome, v.casa, v.grafico) : api.creaTipo(v.nome, v.casa, v.grafico), t('Salvato.'));
  }
  function elimina() {
    const v = voce!;
    void esegui(() => (v.genere === 'sezione' ? eliminaSezione(v.id!) : v.genere === 'materia' ? api.eliminaMateria(v.id!) : api.eliminaTipo(v.id!)), t('Eliminato: {nome}.', { nome: v.nome }));
  }
  // Il titolo resta quello salvato anche mentre si scrive il nome nuovo.
  const salvato = $derived((voce?.genere === 'tipo' ? app.meta?.labels : app.meta?.tags)?.find((x) => x.id === voce?.id)?.name ?? '');
  const titolo = $derived(conferma ? t('Eliminare {nome}?', { nome: salvato }) : voce?.id ? salvato
    : voce?.genere === 'sezione' ? t('Nuova sezione personale') : voce?.genere === 'materia' ? t('Nuova materia') : t('Nuovo tipo'));
</script>

<div class="schermata con-menu materie">
  <a href="#/impostazioni" class="torna"><Icona nome="sinistra" size={20} />{t('Impostazioni classe')}</a>
  <h1 class="titolo sottolineato">{rappresentante ? t('Materie e tipi') : t('Le mie sezioni')}</h1>

  <section aria-label={t('Le mie sezioni')}>
    {#if rappresentante}<h2 class="dato">{t('Le mie sezioni')}</h2>{/if}
    <p class="nota">{t('Le vedi solo tu, per i tuoi eventi privati: corsi, sport, altri impegni.')}</p>
    {#if app.sbloccato}
      <ul class="elenco">
        {#each sezioni as s (s.id)}
          <li>
            <span class="colore" style:background={s.color} aria-hidden="true"></span>
            <span class="chi">{s.name}</span>
            <button type="button" class="collegamento" aria-label={t('Modifica {nome}', { nome: s.name })} onclick={() => apri('sezione', s)}>{t('Modifica')}</button>
          </li>
        {/each}
      </ul>
      <button type="button" class="pulsante tratteggiato" onclick={() => apri('sezione')}>{t('+ Nuova sezione')}</button>
    {:else}
      <button type="button" class="pulsante tratteggiato" onclick={() => (sblocco = true)}>{t('Sblocca con la password per vederle')}</button>
    {/if}
  </section>

  {#if rappresentante}
  <section aria-label={t('Materie')}>
    <h2 class="dato">{t('Materie')}</h2>
    <ul class="elenco">
      {#each materie as m (m.id)}
        <li>
          <span class="colore" style:background={m.color} aria-hidden="true"></span>
          <span class="chi">{m.name}</span>
          <button type="button" class="collegamento" aria-label={t('Modifica {nome}', { nome: m.name })} onclick={() => apri('materia', m)}>{t('Modifica')}</button>
        </li>
      {/each}
    </ul>
    <button type="button" class="pulsante tratteggiato" onclick={() => apri('materia')}>{t('+ Nuova materia')}</button>
  </section>

  <section aria-label={t('Tipi di evento')}>
    <h2 class="dato">{t('Tipi di evento')}</h2>
    <ul class="elenco">
      {#each tipi as x (x.id)}
        <li>
          <span class="chi">{t(x.name)}</span>
          <button type="button" class="collegamento" aria-label={t('Modifica {nome}', { nome: t(x.name) })} onclick={() => apri('tipo', x)}>{t('Modifica')}</button>
        </li>
      {/each}
    </ul>
    <button type="button" class="pulsante tratteggiato" onclick={() => apri('tipo')}>{t('+ Nuovo tipo')}</button>
  </section>
  {/if}
</div>

<Sblocco bind:aperto={sblocco} riga={false} />

{#if voce}
  {@const v = voce}
  <Foglio {titolo} onclose={() => (voce = null)}>
    {#if conferma}
      <p>{v.genere === 'sezione' ? t('Gli eventi restano, ma senza sezione. Non si può annullare.') : v.genere === 'materia' ? t('Gli eventi restano, ma senza materia. Non si può annullare.') : t('Gli eventi restano, ma senza tipo. Non si può annullare.')}</p>
      {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
      <button type="button" class="pulsante pieno grande" disabled={occupato || !app.online} aria-busy={occupato} onclick={elimina}>{t('Elimina per sempre')}</button>
      <button type="button" class="pulsante" onclick={() => (conferma = false)}>{t('Annulla')}</button>
    {:else}
      <form onsubmit={salva}>
        <label class="campo"><span class="dato">{t('Nome')}</span><input bind:value={voce.nome} required maxlength="40" /></label>
        {#if v.genere !== 'tipo'}
          <label class="campo"><span class="dato">{t('Colore')}</span><input type="color" bind:value={voce.colore} /></label>
        {:else}
          <Interruttore nome={t('Giorni senza verifiche')} descrizione={t('Vacanze, ponti, stage: durano giorni interi e il calendario li segna')} attivo={voce.casa} onchange={(v) => (voce!.casa = v)} />
          <Interruttore nome={t('Conta nel grafico')} descrizione={voce.casa ? t('I giorni senza verifiche non contano mai') : t('I suoi eventi pesano nel grafico della settimana')} attivo={voce.grafico && !voce.casa} disabilitato={voce.casa} onchange={(v) => (voce!.grafico = v)} />
        {/if}
        {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
        <button class="pulsante pieno grande" disabled={occupato || !app.online} aria-busy={occupato}>{t('Salva')}</button>
      </form>
      {#if v.id}<button type="button" class="collegamento elimina" disabled={!app.online} onclick={() => (conferma = true)}>{v.genere === 'sezione' ? t('Elimina sezione…') : v.genere === 'materia' ? t('Elimina materia…') : t('Elimina tipo…')}</button>{/if}
    {/if}
  </Foglio>
{/if}

<style>
  .materie { gap: 16px; }
  .titolo { margin-top: -8px; font-size: clamp(42px, 12vw, 54px); }
  section { display: flex; flex-direction: column; gap: 8px; }
  .elenco > li { min-height: 56px; }
  .nota { font-size: var(--t-s); color: var(--inchiostro-2); }
  .colore { flex: none; width: 14px; height: 14px; border-radius: 50%; }
  .chi { flex: 1; min-width: 0; font-size: var(--t-b); overflow-wrap: anywhere; }
  form { display: flex; flex-direction: column; gap: 16px; }
  .elimina { align-self: center; color: var(--accento); }
</style>
