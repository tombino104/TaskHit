<!-- Scrivere un annuncio: gruppo, testo con le menzioni (@) e se è importante. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { t } from '../i18n';
  import Foglio from './Foglio.svelte';
  import Interruttore from './Interruttore.svelte';
  import { api, type Gruppo, type Membro } from '../api';
  import { app, avvisa, messaggio, sincronizza } from '../store.svelte';
  import { inserisciMenzione, menzionati, menzioneInCorso, suggerimenti } from '../annunci';
  import { etichettaGruppo } from '../events';

  let { gruppi, onclose }: { gruppi: Gruppo[]; onclose: () => void } = $props();

  let gruppo = $state(untrack(() => (gruppi.find((g) => g.kind === 'classe') ?? gruppi[0]!).id));
  let testo = $state('');
  let cursore = $state(0);
  let importante = $state(false);
  let errore = $state('');
  let occupato = $state(false);
  let area = $state<HTMLTextAreaElement>();

  const membri = $derived((gruppi.find((g) => g.id === gruppo)?.members ?? []).filter((m) => m.id !== app.utente?.id));
  const inCorso = $derived(menzioneInCorso(testo, cursore));
  // Dopo una menzione completa non si ripropone la stessa persona.
  const proposti = $derived(inCorso && !membri.some((m) => inCorso.cerca.startsWith(`${m.name} `)) ? suggerimenti(membri, inCorso.cerca) : []);

  const segui = () => (cursore = area?.selectionStart ?? testo.length);

  async function metti(nuovo: string, dove: number) {
    testo = nuovo; cursore = dove;
    await tick();
    area?.focus(); area?.setSelectionRange(dove, dove);
  }
  const scegli = (m: Membro) => { if (inCorso) void metti(...(Object.values(inserisciMenzione(testo, inCorso.da, cursore, m.name)) as [string, number])); };
  /** Il pulsante «Menziona» scrive la @ dove si trova il cursore. */
  function chiocciola() {
    const prima = testo.slice(0, cursore);
    const segno = !prima || /\s$/.test(prima) ? '@' : ' @';
    void metti(prima + segno + testo.slice(cursore), prima.length + segno.length);
  }

  async function pubblica(e: SubmitEvent) {
    e.preventDefault();
    errore = ''; occupato = true;
    try {
      await api.pubblicaAnnuncio({ group_id: gruppo, text: testo, important: importante, mentions: menzionati(testo, membri) });
      await sincronizza();
      avvisa(t('Annuncio pubblicato.'));
      onclose();
    } catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }
</script>

<Foglio titolo={t('Nuovo annuncio')} {onclose}>
  <form onsubmit={pubblica}>
    {#if gruppi.length > 1}
      <label class="campo"><span class="dato">{t('A chi')}</span>
        <select bind:value={gruppo}>{#each gruppi as g (g.id)}<option value={g.id}>{etichettaGruppo(g)}</option>{/each}</select>
      </label>
    {/if}
    <div class="scrittura">
      <textarea bind:this={area} bind:value={testo} rows="5" maxlength="2000" aria-label={t('Testo dell’annuncio')}
        placeholder={t('Scrivi l’annuncio. Con @ menzioni un compagno.')} oninput={segui} onkeyup={segui} onclick={segui}></textarea>
      {#if proposti.length}
        <div class="proposti" role="group" aria-label={t('Persone da menzionare')}>
          {#each proposti as m (m.id)}<button type="button" class="scelta" onclick={() => scegli(m)}>@{m.name}</button>{/each}
        </div>
      {:else}
        <button type="button" class="collegamento menziona" onclick={chiocciola}>{t('@ Menziona qualcuno')}</button>
      {/if}
    </div>
    <Interruttore nome={t('Importante')} descrizione={t('La notifica arriva subito a tutti, anche di notte')} attivo={importante} onchange={(v) => (importante = v)} />
    {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
    <button type="submit" class="pulsante pieno" disabled={occupato || !app.online || !testo.trim()}>{t('Pubblica')}</button>
  </form>
</Foglio>

<style>
  form { display: flex; flex-direction: column; gap: 16px; }
  .scrittura { display: flex; flex-direction: column; align-items: flex-start; gap: 8px; }
  .proposti { display: flex; flex-wrap: wrap; gap: 6px; }
  .menziona { min-height: 36px; font-size: var(--t-m); }
</style>
