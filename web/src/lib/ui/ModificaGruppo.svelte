<script lang="ts">
  import { t } from '../i18n';
  // Nome di un gruppo, oppure la sua eliminazione: prima si dice quanto va perso.
  import { untrack } from 'svelte';
  import Foglio from './Foglio.svelte';
  import { api, type Gruppo } from '../api';
  import { app, avvisa, messaggio, sincronizza } from '../store.svelte';

  let { gruppo, onclose, onfatto }: { gruppo: Gruppo; onclose: () => void; onfatto?: () => unknown } = $props();
  let nome = $state(untrack(() => gruppo.name));
  let perdite = $state<{ events: number; groups: number } | null>(null);
  let errore = $state('');
  let occupato = $state(false);

  async function esegui(op: () => Promise<unknown>) {
    errore = ''; occupato = true;
    try { await op(); } catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }
  function salva(ev: SubmitEvent) {
    ev.preventDefault();
    void esegui(async () => {
      await api.rinominaGruppo(gruppo.id, nome);
      await sincronizza();
      avvisa(t('Salvato.'));
      onclose();
    });
  }
  const chiedi = () => esegui(async () => { perdite = await api.perditeGruppo(gruppo.id); });
  const elimina = () => esegui(async () => {
    const eliminato = gruppo.name;
    await api.cancellaGruppo(gruppo.id);
    onclose();
    await sincronizza();
    await onfatto?.();
    avvisa(t('Eliminato: {nome}.', { nome: eliminato }));
  });
</script>

<Foglio titolo={perdite ? t('Eliminare {nome}?', { nome: gruppo.name }) : gruppo.name} {onclose}>
  {#if perdite}
    <p>{perdite.events === 1 ? t('Si cancella 1 evento pubblicato.') : t('Si cancellano {n} eventi pubblicati.', { n: perdite.events })}
      {#if perdite.groups}{perdite.groups === 1 ? t('Sparisce anche 1 gruppo al suo interno.') : t('Spariscono anche {n} gruppi al suo interno.', { n: perdite.groups })}{/if}</p>
    <p class="nota">{t('Si perdono anche gli inviti. Gli account restano. Non si può annullare.')}</p>
    {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
    <button type="button" class="pulsante pieno grande" disabled={occupato || !app.online} aria-busy={occupato} onclick={elimina}>{t('Elimina per sempre')}</button>
    <button type="button" class="pulsante" onclick={() => (perdite = null)}>{t('Annulla')}</button>
  {:else}
    <form onsubmit={salva}>
      <label class="campo"><span class="dato">{t('Nome')}</span><input bind:value={nome} required maxlength="40" /></label>
      {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
      <button class="pulsante pieno grande" disabled={occupato || !app.online} aria-busy={occupato}>{t('Salva')}</button>
    </form>
    <button type="button" class="collegamento elimina" disabled={!app.online} onclick={chiedi}>{gruppo.kind === 'classe' ? t('Elimina classe…') : t('Elimina gruppo…')}</button>
  {/if}
</Foglio>

<style>
  form { display: flex; flex-direction: column; gap: 16px; }
  .elimina { align-self: center; color: var(--accento); }
</style>
