<!-- Gli appunti collegati a un evento: note, cartelle e cartelle delle materie. Rappresentanti e nerd
     collegano da sé; gli altri lo chiedono, e qui si decide. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { t } from '../i18n';
  import Foglio from './Foglio.svelte';
  import Icona from './Icona.svelte';
  import { api, type Collegamento, type Collegato } from '../api';
  import { app, avvisa, messaggio, sincronizza } from '../store.svelte';
  import type { Evento } from '../events';
  import { aggiorna, carica, note } from '../note/note.svelte';
  import { collegabili, destinazioneDi, nomeDi } from '../note/collegamenti';

  let { evento }: { evento: Evento } = $props();

  onMount(() => void carica().then(aggiorna));

  const gruppo = $derived(app.meta?.groups.find((g) => g.id === evento.group_id));
  const approva = $derived(!!gruppo?.mine && (app.utente?.role === 'rappresentante' || app.utente?.role === 'nerd'));
  const qui = $derived(note.collegamenti.filter((l) => l.event_id === evento.id));
  const materie = $derived(app.meta?.tags.filter((m) => !m.mia) ?? []);
  const gruppi = $derived(app.meta?.groups.filter((g) => g.mine && !g.work) ?? []);
  const dati = $derived({ note: note.classe, cartelle: note.cartelle, materie, gruppi });
  const mostra = $derived(!!app.utente && app.utente.role !== 'admin' && !evento.privato && !evento.attesa);

  // Aprire l'evento vale come aver letto l'esito delle proprie richieste.
  $effect(() => {
    if (!app.online) return;
    const lette = app.inbox.items.filter((i) => i.kind === 'note' && !i.read && i.payload.event?.id === evento.id && i.payload.action !== 'link');
    if (!lette.length) return;
    untrack(() => void Promise.all(lette.map((i) => api.notaLetta(i.payload.note!.id))).then(sincronizza).catch(() => {}));
  });

  let aperto = $state(false);
  let cerca = $state('');
  let errore = $state('');
  let occupato = $state(false);
  const scelte = $derived(aperto ? collegabili(dati, qui, cerca) : []);

  async function esegui(op: () => Promise<unknown>, fatto: string) {
    errore = ''; occupato = true;
    try { await op(); await aggiorna(); aperto = false; avvisa(fatto); void sincronizza().catch(() => {}); }
    catch (e) { errore = messaggio(e); if (!aperto) avvisa(errore); }
    finally { occupato = false; }
  }
  function collega(cosa: Collegato) {
    let attesa = false;
    void esegui(async () => { attesa = (await api.collegaAppunti(evento.id, cosa)).pending; }, '').then(() => {
      if (!errore) avvisa(attesa ? t('Richiesta mandata a chi la deve approvare.') : t('Appunti collegati.'));
    });
  }
  const decidi = (l: Collegamento, si: boolean) => void esegui(() => api.decidiCollegamento(l.id, si), si ? t('Appunti collegati.') : t('Richiesta rifiutata.'));
  const togli = (l: Collegamento) => void esegui(() => api.togliCollegamento(l.id), l.pending ? t('Richiesta ritirata.') : t('Appunti scollegati.'));
</script>

{#if mostra}
  <section class="appunti">
    <h2 class="dato">{t('Appunti')}{qui.length ? ` · ${qui.length}` : ''}</h2>
    {#if qui.length}
      <ul>
        {#each qui as l (l.id)}
          {@const n = nomeDi(dati, l)}
          <li class:sospesa={l.pending}>
            <a href={destinazioneDi(l)}>
              <Icona nome={l.note_id ? 'nota' : 'cartella'} size={18} />
              <span class="voce"><span>{n.nome}</span><span class="dato tenue">{n.dove}{l.pending ? ` · ${t('in attesa, chiesta da {chi}', { chi: l.requester ?? t('qualcuno') })}` : ''}</span></span>
            </a>
            {#if l.can_decide}
              <span class="decidi">
                <button type="button" class="pulsante pieno" disabled={occupato || !app.online} onclick={() => decidi(l, true)}>{t('Approva')}</button>
                <button type="button" class="collegamento" disabled={occupato || !app.online} onclick={() => decidi(l, false)}>{t('Rifiuta')}</button>
              </span>
            {:else if l.can_delete}
              <button type="button" class="tondo" aria-label={l.pending ? t('Ritira la richiesta per {nome}', { nome: n.nome }) : t('Scollega {nome}', { nome: n.nome })} disabled={occupato || !app.online} onclick={() => togli(l)}><Icona nome="chiudi" size={16} /></button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    <button type="button" class="pulsante tratteggiato" disabled={!app.online} onclick={() => { cerca = ''; errore = ''; aperto = true; }}>
      <Icona nome="graffetta" size={18} />{approva ? t('Collega appunti') : t('Chiedi di collegare appunti')}</button>
  </section>
{/if}

{#if aperto}
  <Foglio titolo={approva ? t('Collega appunti') : t('Chiedi di collegare appunti')} onclose={() => (aperto = false)}>
    {#if !approva}<p class="lede">{t('Li vedranno nell’evento dopo l’approvazione di un rappresentante o di un nerd.')}</p>{/if}
    <input type="search" class="cerca" bind:value={cerca} placeholder={t('Cerca note e cartelle')} aria-label={t('Cerca note e cartelle')} />
    {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
    <ul class="scelta-appunti">
      {#each scelte as s (s.chiave)}
        <li><button type="button" disabled={occupato} onclick={() => collega(s.cosa)}>
          <Icona nome={'note_id' in s.cosa ? 'nota' : 'cartella'} size={18} />
          <span class="voce"><span>{s.nome}</span><span class="dato tenue">{s.dove}</span></span>
        </button></li>
      {:else}
        <li class="vuoto">{cerca ? t('Niente con questo nome.') : t('Non ci sono note o cartelle da collegare.')}</li>
      {/each}
    </ul>
  </Foglio>
{/if}

<style>
  .appunti { display: flex; flex-direction: column; align-items: stretch; gap: 8px; padding-top: 4px; }
  ul { display: flex; flex-direction: column; }
  .appunti li { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; border-bottom: 1px solid var(--filetto); padding: 4px 0; }
  .appunti li.sospesa { border-bottom-style: dashed; }
  a, .scelta-appunti button { display: flex; flex: 1; align-items: center; gap: 10px; min-width: 0; min-height: 48px; text-align: left; }
  .voce span { overflow-wrap: anywhere; }
  .decidi { display: flex; align-items: center; gap: 12px; }
  .cerca { width: 100%; min-height: 44px; border: 0; border-bottom: 1px solid var(--inchiostro); border-radius: 0; background: transparent; font-size: var(--t-l); }
  .scelta-appunti { max-height: 46dvh; overflow-y: auto; }
  .scelta-appunti li { display: flex; border-bottom: 1px solid var(--filetto); }
  .vuoto { padding: 14px 0; color: var(--attenuato); font-size: var(--t-m); }
</style>
