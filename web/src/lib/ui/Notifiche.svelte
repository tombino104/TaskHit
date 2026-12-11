<script lang="ts">
  // Impostazioni delle notifiche: interruttore del dispositivo, cosa ricevere, prova.
  import { t } from '../i18n';
  import Interruttore from './Interruttore.svelte';
  import { api, type PreferenzePush } from '../api';
  import { app, avvisa, messaggio } from '../store.svelte';
  import { attivaNotifiche, disattivaNotifiche, notifiche, rileggiPreferenze, salvaPreferenze } from '../notifiche.svelte';
  import { onMount } from 'svelte';

  let errore = $state('');
  let occupato = $state(false);

  onMount(() => { if (app.online && notifiche.supporto === 'si') void rileggiPreferenze(); });

  const VOCI: [keyof PreferenzePush, string, string][] = [
    ['added', t('Nuovi eventi pubblici'), t('Quando qualcuno aggiunge un evento per la classe')],
    ['changed', t('Modifiche ed eliminazioni'), t('Date, orari o eventi annullati')],
    ['announcements', t('Annunci'), t('Quelli importanti e quelli che ti menzionano arrivano sempre')],
    ['chat', t('Chat rappresentanti'), t('I messaggi degli altri rappresentanti; le menzioni arrivano sempre')],
    ['reminders', t('Promemoria'), t('Gli avvisi che imposti su ogni evento')],
    ['proposals', t('Proposte'), t('Richieste da approvare ed esito delle tue')],
    ['quiet', t('Non disturbare'), t('Dalle 22:00 alle 07:00 le novità aspettano il mattino, tranne gli annunci importanti')],
  ];

  async function esegui(op: () => Promise<unknown>, fatto = '') {
    errore = ''; occupato = true;
    try { await op(); if (fatto) avvisa(fatto); }
    catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }
  // Nessuna attesa prima della richiesta di permesso: deve partire dal tocco.
  const cambia = (attivare: boolean) => esegui(attivare ? () => attivaNotifiche(app.utente!.id, app.eventi) : disattivaNotifiche);
</script>

<section>
  <h2 class="dato">{t('Notifiche push')}</h2>
  {#if notifiche.supporto === 'installa'}
    <p class="nota">{t('Su iPhone e iPad le notifiche arrivano solo all’app installata: in Safari tocca Condividi, poi «Aggiungi alla schermata Home», e apri TaskHit da lì.')}</p>
  {:else if notifiche.supporto === 'no'}
    <p class="nota">{t('Questo browser non supporta le notifiche.')}</p>
  {:else}
    <Interruttore nome={t('Notifiche su questo dispositivo')} attivo={notifiche.attive} disabilitato={occupato || !app.online} onchange={cambia} />
    {#if notifiche.permesso === 'denied'}
      <p class="nota">{t('Le notifiche sono bloccate: consentile a TaskHit nelle impostazioni del dispositivo o del browser.')}</p>
    {/if}
    {#if notifiche.preferenze}
      {@const p = notifiche.preferenze}
      {#each VOCI.filter(([id]) => id !== 'chat' || app.utente?.role === 'rappresentante') as [id, nome, descrizione] (id)}
        <Interruttore {nome} {descrizione} attivo={p[id] ?? true} disabilitato={!notifiche.attive || !app.online}
          onchange={(v) => esegui(() => salvaPreferenze({ ...$state.snapshot(p), [id]: v }))} />
      {/each}
    {/if}
    {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
    <button type="button" class="pulsante prova" disabled={!notifiche.attive || occupato || !app.online}
      onclick={() => esegui(() => api.provaPush(), t('Notifica di prova inviata.'))}>{t('Invia una notifica di prova')}</button>
  {/if}
</section>

<style>
  section { display: flex; flex-direction: column; }
  h2 { margin-bottom: 4px; }
  p { margin-top: 8px; }
  .prova { margin-top: 16px; font-size: var(--t-m); }
</style>
