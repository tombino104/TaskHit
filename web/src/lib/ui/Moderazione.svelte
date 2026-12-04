<script lang="ts">
  import { frecce } from '../frecce';
  import { t } from '../i18n';
  // Le azioni su un account: usata dall'admin (Persone) e dai rappresentanti (La mia classe), che qui scelgono anche tra alunno e nerd.
  import Foglio from './Foglio.svelte';
  import { api, type Azione, type Moderato } from '../api';
  import { app, avvisa, messaggio, sincronizza } from '../store.svelte';
  import { commuta } from '../events';
  import { DURATE, MOTIVI, nomiMotivi, statoBlocco } from '../moderazione';

  let { persona, onclose, onfatto }: { persona: Moderato; onclose: () => void; onfatto?: () => unknown } = $props();

  let azione = $state<Azione | 'ruolo' | ''>('');
  let motivi = $state<string[]>([]);
  let testo = $state('');
  let giorni = $state<number | null>(7);
  let errore = $state('');
  let occupato = $state(false);
  let richiesta = false;

  /** L'altro ruolo tra alunno e nerd; l'admin cambia i ruoli dalla scheda della persona. */
  const altroRuolo = $derived(app.utente?.role !== 'rappresentante' || persona.block ? null
    : persona.role === 'alunno' ? 'nerd' as const : persona.role === 'nerd' ? 'alunno' as const : null);
  const AZIONI = $derived<[Azione | 'ruolo', string][]>([
    ...(altroRuolo ? [['ruolo', altroRuolo === 'nerd' ? t('Rendi Nerd') : t('Rendi Alunno')] as ['ruolo', string]] : []),
    ...(persona.block ? [['riattiva', persona.block.kind === 'espulso' ? t('Annulla l’espulsione') : t('Riattiva l’account')] as [Azione, string]] : []),
    ...(persona.renaming ? [['annulla_nome', t('Annulla la richiesta di nome')] as [Azione, string]] : []),
    ...(persona.block?.kind === 'espulso' ? [] : [
      ['sospendi', t('Sospendi')] as [Azione, string],
      ['nome', t('Chiedi di cambiare nome')] as [Azione, string],
      ...(persona.photo ? [['foto', t('Togli la foto')] as [Azione, string]] : []),
      ['espelli', t('Espelli')] as [Azione, string],
    ]),
  ]);
  const RUOLO = $derived(AZIONI.filter(([id]) => id === 'ruolo'));
  const MODERAZIONE = $derived(AZIONI.filter(([id]) => id !== 'ruolo'));
  const conMotivo = $derived(azione === 'sospendi' || azione === 'espelli' || azione === 'nome');
  const SPIEGA: Record<Azione | 'ruolo', string> = $derived({
    ruolo: altroRuolo === 'nerd' ? t('Potrà proporre modifiche agli eventi della classe: le approvano i rappresentanti.') : t('Non potrà più proporre modifiche agli eventi della classe.'),
    sospendi: t('Esce subito e non può entrare. Al prossimo accesso legge il motivo.'),
    espelli: app.utente?.role === 'rappresentante' ? t('Esce dalla classe e l’account resta bloccato, con il motivo. Se ci sono altri rappresentanti devono approvare tutti.') : t('Esce dalla classe e l’account resta bloccato, con il motivo.'),
    nome: t('Potrà solo leggere finché non sceglie un nome diverso.'),
    foto: t('La foto viene cancellata. Potrà caricarne un’altra.'),
    riattiva: persona.block?.kind === 'espulso' ? t('Torna nella classe e potrà di nuovo entrare.') : t('Potrà di nuovo entrare.'),
    annulla_nome: t('Non dovrà più cambiare nome.'),
  });

  async function conferma() {
    if (!azione) return;
    if (conMotivo && !motivi.length && !testo.trim()) { errore = t('Scrivi il motivo oppure scegline uno.'); return; }
    errore = ''; occupato = true;
    try {
      if (azione === 'ruolo') await api.salvaPersona(persona.id, { role: altroRuolo! });
      else if ((await api.sanziona(persona.id, {
        action: azione,
        ...(conMotivo ? { tags: $state.snapshot(motivi), reason: testo.trim() || undefined } : {}),
        ...(azione === 'sospendi' && giorni ? { days: giorni } : {}),
      })).pending) richiesta = true;
      await sincronizza();
      await onfatto?.();
      avvisa(richiesta ? t('Richiesta inviata agli altri rappresentanti.') : t('Fatto.'));
      onclose();
    } catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }
</script>

{#snippet gruppo(titolo: string, voci: [Azione | 'ruolo', string][])}
  <fieldset>
    <legend class="dato">{titolo}</legend>
    <div class="scelte" role="radiogroup" {@attach frecce} aria-label={titolo}>
      {#each voci as [id, nome] (id)}
        <button type="button" role="radio" class="scelta" aria-checked={azione === id} onclick={() => { azione = id; errore = ''; }}>{nome}</button>
      {/each}
    </div>
  </fieldset>
{/snippet}

<Foglio titolo={persona.name} {onclose}>
  {#if persona.block}
    <p class="errore">{statoBlocco(persona.block)}{persona.block.tags.length ? ` · ${nomiMotivi(persona.block.tags)}` : ''}{persona.block.reason ? ` · «${persona.block.reason}»` : ''}</p>
  {/if}
  {#if RUOLO.length}{@render gruppo(t('Ruolo'), RUOLO)}{/if}
  {#if MODERAZIONE.length}{@render gruppo(RUOLO.length ? t('Moderazione') : t('Cosa vuoi fare'), MODERAZIONE)}{/if}
  {#if azione}<p class="nota spiega">{SPIEGA[azione]}</p>{/if}

  {#if conMotivo}
    <fieldset>
      <legend class="dato">{t('Motivo · scegline uno o scrivilo')}</legend>
      {#each MOTIVI as m (m.id)}
        <label class="spunta"><input type="checkbox" checked={motivi.includes(m.id)} onchange={() => (motivi = commuta(motivi, m.id))} /><span>{m.nome}</span></label>
      {/each}
    </fieldset>
    <label><span class="dato">{t('Spiegazione')}{motivi.length ? t(' · facoltativa') : t(' · obbligatoria')}</span>
      <textarea rows="3" bind:value={testo} maxlength="500" placeholder={t('La leggerà la persona interessata')}></textarea></label>
  {/if}

  {#if azione === 'sospendi'}
    <fieldset>
      <legend class="dato">{t('Durata')}</legend>
      <div class="scelte" role="radiogroup" {@attach frecce} aria-label={t('Durata')}>
        {#each DURATE as [n, nome] (nome)}<button type="button" role="radio" class="scelta" aria-checked={giorni === n} onclick={() => (giorni = n)}>{nome}</button>{/each}
      </div>
    </fieldset>
  {/if}

  {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
  <button type="button" class="pulsante accento grande" disabled={!azione || occupato || !app.online} aria-busy={occupato} onclick={conferma}>
    {azione ? AZIONI.find(([id]) => id === azione)?.[1] : t('Scegli un’azione')}
  </button>
</Foglio>

<style>
  legend { padding: 0 0 8px; }
  .spiega { padding-top: 8px; }
  .spunta { display: flex; align-items: center; gap: 8px; min-height: 44px; border-bottom: 1px solid var(--filetto); }
  label textarea { margin-top: 6px; }
</style>
