<!-- Aprire le interrogazioni a turno: argomento, materia e le date con i loro posti. -->
<script lang="ts">
  import { frecce } from '../frecce';
  import { untrack } from 'svelte';
  import { t } from '../i18n';
  import Icona from '../ui/Icona.svelte';
  import CampoData from '../ui/CampoData.svelte';
  import CampoOrario from '../ui/CampoOrario.svelte';
  import RigaCampo from '../ui/RigaCampo.svelte';
  import { api } from '../api';
  import { app, avvisa, messaggio, sincronizza } from '../store.svelte';
  import { indietro, rotta, sostituisci } from '../router.svelte';
  import { etichettaGruppo } from '../events';
  import { gruppiPerTurni } from '../plugins';
  import { aSecondi, chiave, chiaveValida, daChiave, dataBreve, piuGiorni } from '../dates';

  const MASSIMO_DATE = 12;
  const MASSIMO_POSTI = 40;

  const gruppi = $derived(gruppiPerTurni(app.utente, app.meta));
  const arg = untrack(() => rotta.arg);
  const domani = chiave(piuGiorni(new Date(), 1));
  let titolo = $state('');
  let materia = $state<string | null>(null);
  let gruppo = $state(untrack(() => (gruppi.find((g) => g.kind === 'classe') ?? gruppi[0])?.id ?? ''));
  let serie = 0;
  let date = $state([{ n: serie, giorno: chiaveValida(arg) && arg >= domani ? arg : domani, ora: '08:00', posti: 4 }]);
  let chiude = $state(false);
  let giornoChiusura = $state(chiave(new Date()));
  let oraChiusura = $state('20:00');
  let descrizione = $state('');
  let aperte = $state({ chiusura: false, descrizione: false });
  let errore = $state('');
  let occupato = $state(false);

  const testoChiusura = $derived(chiude ? `${giornoChiusura ? dataBreve(daChiave(giornoChiusura)) : t('Scegli')}, ${oraChiusura}` : t('Nessuna'));

  function aggiungi() {
    const ultima = date.at(-1)!;
    date.push({ ...ultima, n: ++serie, giorno: chiave(piuGiorni(daChiave(ultima.giorno || domani), 1)) });
  }

  async function apri(ev: SubmitEvent) {
    ev.preventDefault(); errore = '';
    if (!titolo.trim()) { errore = t('Scrivi un titolo.'); return; }
    if (date.some((d) => !d.giorno || !d.ora)) { errore = t('Scegli data e ora.'); return; }
    const quando = date.map((d) => ({ starts_at: aSecondi(d.giorno, d.ora), seats: d.posti }));
    if (quando.some((d) => d.starts_at * 1000 <= Date.now())) { errore = t('Le date devono essere nel futuro.'); return; }
    if (new Set(quando.map((d) => d.starts_at)).size !== quando.length) { errore = t('Ci sono due date uguali.'); return; }
    let closes_at: number | undefined;
    if (chiude) {
      closes_at = giornoChiusura && oraChiusura ? aSecondi(giornoChiusura, oraChiusura) : 0;
      if (closes_at * 1000 <= Date.now()) { aperte.chiusura = true; errore = t('La chiusura deve essere nel futuro.'); return; }
    }
    occupato = true;
    try {
      const { event_ids } = await api.creaTurni({
        group_id: gruppo, title: titolo.trim(), description: descrizione.trim() || null, tag_id: materia,
        label_id: app.meta?.labels.find((x) => !x.hidden && x.name === 'Interrogazione')?.id ?? null, closes_at, dates: quando,
      });
      await sincronizza();
      avvisa(t('Turni aperti.'));
      sostituisci(`evento/${event_ids[0]}`);
    } catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }
</script>

<div class="pagina" data-non-ricaricare>
  <header>
    <span class="dato">{t('Interrogazione a turno')}</span>
    <button type="button" class="tondo" aria-label={t('Chiudi')} onclick={() => indietro()}><Icona nome="chiudi" /></button>
  </header>

  {#if !gruppi.length}
    <div class="schermata"><p class="lede">{t('Le interrogazioni a turno le aprono i rappresentanti, quando il plugin è acceso in classe.')}</p></div>
  {:else}
    <form onsubmit={apri} novalidate>
      <label class="campo">
        <span class="dato">{t('Titolo')}</span>
        <input class="titolo-turni" bind:value={titolo} maxlength="120" placeholder={t('Su cosa si viene interrogati?')} />
      </label>

      <div role="radiogroup" {@attach frecce} aria-label={t('Materia')} class="scelte">
        {#each app.meta?.tags.filter((x) => !x.mia) ?? [] as m (m.id)}
          <button type="button" role="radio" class="scelta materia" aria-checked={materia === m.id} onclick={() => (materia = materia === m.id ? null : m.id)}>
            <i class="quadratino grande" style:background={m.color}></i>{m.name}
          </button>
        {/each}
      </div>

      {#if gruppi.length > 1}
        <label class="campo"><span class="dato">{t('A chi')}</span>
          <select bind:value={gruppo}>{#each gruppi as g (g.id)}<option value={g.id}>{etichettaGruppo(g)}</option>{/each}</select>
        </label>
      {/if}

      <fieldset>
        <legend class="dato">{t('Date e posti')}</legend>
        {#each date as d, i (d.n)}
          <div class="data">
            <div class="quando">
              <CampoData etichetta={t('Data')} tipo="date" bind:valore={d.giorno} testo={d.giorno ? dataBreve(daChiave(d.giorno)) : t('Scegli')} />
              <CampoOrario etichetta={t('Alle')} bind:valore={d.ora} />
            </div>
            <div class="posti">
              <span>{t('Posti')}</span>
              <button type="button" class="tondo" aria-label={t('Un posto in meno')} disabled={d.posti <= 1} onclick={() => d.posti--}><Icona nome="meno" size={18} /></button>
              <output class="mono">{d.posti}</output>
              <button type="button" class="tondo" aria-label={t('Un posto in più')} disabled={d.posti >= MASSIMO_POSTI} onclick={() => d.posti++}><Icona nome="piu" size={18} /></button>
              {#if date.length > 1}<button type="button" class="collegamento togli" onclick={() => date.splice(i, 1)}>{t('Togli')}</button>{/if}
            </div>
          </div>
        {/each}
        {#if date.length < MASSIMO_DATE}
          <button type="button" class="pulsante tratteggiato aggiungi" onclick={aggiungi}><Icona nome="piu" size={16} />{t('Aggiungi data')}</button>
        {/if}
      </fieldset>

      <div class="righe">
        <RigaCampo nome={t('Chiusura prenotazioni')} valore={testoChiusura} bind:aperta={aperte.chiusura}>
          <div role="radiogroup" {@attach frecce} aria-label={t('Chiusura prenotazioni')} class="segmenti scegli">
            <button type="button" role="radio" aria-checked={!chiude} onclick={() => (chiude = false)}>{t('Nessuna')}</button>
            <button type="button" role="radio" aria-checked={chiude} onclick={() => (chiude = true)}>{t('Entro il…')}</button>
          </div>
          {#if chiude}
            <div class="quando">
              <CampoData etichetta={t('Il giorno')} tipo="date" bind:valore={giornoChiusura} testo={giornoChiusura ? dataBreve(daChiave(giornoChiusura)) : t('Scegli')} />
              <CampoOrario etichetta={t('Alle')} bind:valore={oraChiusura} />
            </div>
          {/if}
        </RigaCampo>
        <RigaCampo nome={t('Descrizione')} valore={descrizione.trim() || t('Aggiungi')} bind:aperta={aperte.descrizione}>
          <textarea aria-label={t('Descrizione')} rows="3" bind:value={descrizione} maxlength="4000" placeholder={t('Argomenti, pagine, cosa portare…')}></textarea>
        </RigaCampo>
      </div>

      <footer>
        <div>
          {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
          <p class="spiegazione"><Icona nome="info" size={16} /><span>{app.online ? t('Ogni data diventa un’interrogazione nel calendario. Vale chi si prenota prima.') : t('Sei offline: per salvare serve la connessione.')}</span></p>
          <button class="pulsante pieno grande" disabled={occupato || !app.online} aria-busy={occupato}>{occupato ? t('Salvo…') : t('Apri i turni')}</button>
        </div>
      </footer>
    </form>
  {/if}
</div>

<style>
  .pagina { width: 100%; max-width: 620px; margin: 0 auto; min-height: 100dvh; display: flex; flex-direction: column; }
  header { padding: var(--alto) 16px 10px 24px; display: flex; align-items: center; justify-content: space-between; border-bottom: 1px solid var(--filetto); }
  header .dato { font-size: var(--t-xs); letter-spacing: .1em; }
  form { flex: 1; display: flex; flex-direction: column; gap: 24px; padding-top: 18px; }
  form > :not(footer) { margin-left: 24px; margin-right: 24px; }
  .titolo-turni.titolo-turni { font-family: var(--font-titoli); font-size: clamp(28px, 9vw, 36px); line-height: 1.1; padding: 4px 0 8px; }
  legend { padding: 0 0 10px; }
  .data { display: flex; flex-direction: column; gap: 8px; padding: 0 0 16px; margin-bottom: 12px; border-bottom: 1px solid var(--filetto); }
  .quando { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
  .posti { display: flex; align-items: center; gap: 12px; font-size: var(--t-m); }
  .posti > span { margin-right: auto; }
  output { min-width: 2ch; text-align: center; font-size: var(--t-xl); }
  .tondo:disabled { opacity: .35; }
  .togli { min-height: 36px; }
  .aggiungi { width: 100%; }
  .righe { display: flex; flex-direction: column; border-top: 1px solid var(--filetto); }
  .scegli { margin-bottom: 12px; }
  textarea { width: 100%; }
  footer { position: sticky; bottom: 0; z-index: 5; margin-top: auto; background: var(--sfondo); border-top: 1px solid var(--filetto); }
  footer div { display: flex; flex-direction: column; gap: 8px; padding: 14px 24px calc(16px + var(--basso)); }
  .spiegazione { display: flex; gap: 8px; align-items: flex-start; font-size: var(--t-s); line-height: 1.4; color: var(--inchiostro-2); }
</style>
