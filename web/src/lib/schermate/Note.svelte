<!-- Le note: a sinistra le cartelle (le proprie e una per materia), a destra quello che c'è dentro. -->
<script lang="ts">
  import { t } from '../i18n';
  import { onMount } from 'svelte';
  import Foglio from '../ui/Foglio.svelte';
  import Icona from '../ui/Icona.svelte';
  import Sblocco from '../ui/Sblocco.svelte';
  import { api } from '../api';
  import { app, avvisa, messaggio } from '../store.svelte';
  import { rotta } from '../router.svelte';
  import { colore } from '../events';
  import { dataBreve, daSecondi } from '../dates';
  import { aggiorna, carica, note } from '../note/note.svelte';
  import { alberoCartelle, alberoPersonale, daApprovare, leggiLuogo, nelLuogo, ordina, scriviLuogo, trova, voceClasse, type Luogo, type Ordine, type Voce } from '../note/cartelle';
  import { testoSemplice } from '../note/markdown';

  const io = $derived(app.utente?.id ?? '');
  const luogo = $derived(leggiLuogo(rotta.arg));
  $effect(() => { void app.sbloccato; void io; void carica(); });
  onMount(() => void aggiorna());

  const materie = $derived(app.meta?.tags.filter((m) => !m.mia) ?? []);
  const gruppi = $derived(app.meta?.groups.filter((g) => g.mine && !g.work) ?? []);
  const gestisce = $derived(app.utente?.role === 'rappresentante' || app.utente?.role === 'nerd');

  const voci = $derived<Voce[]>([
    ...note.classe.map((n) => voceClasse(n, io)),
    ...note.personali.map((n): Voce => ({ genere: 'personale', chiave: `p.${n.id}`, nota: n, titolo: n.title, corpo: n.body, materia: n.tag_id, quando: n.updated_at, attesa: n.attesa, errore: n.errore })),
  ]);
  const quante = (l: Luogo) => voci.filter((v) => nelLuogo(v, l, io)).length;
  const approvare = $derived(note.classe.filter((n) => daApprovare(n, io)).length);
  const personali = $derived(alberoPersonale(note.personali));
  const senzaMateria = $derived(quante({ tipo: 'materia', id: null }) + note.cartelle.filter((c) => !c.tag_id).length);

  let cerca = $state('');
  let ordine = $state<Ordine>('recenti');
  /** Senza un luogo scelto, sullo schermo largo si mostrano le proprie; la ricerca guarda ovunque. */
  const dove = $derived<Luogo>(luogo ?? { tipo: 'mie' });
  const elenco = $derived(ordina(trova(cerca.trim() ? voci : voci.filter((v) => nelLuogo(v, dove, io)), cerca), ordine));

  const nomeMateria = (id: string | null) => (id ? (materie.find((m) => m.id === id)?.name ?? t('Senza materia')) : t('Senza materia'));
  const cartella = $derived(dove.tipo === 'cartella' ? note.cartelle.find((c) => c.id === dove.id) : undefined);
  const titolo = $derived(cerca.trim() ? t('Risultati') : dove.tipo === 'mie' ? t('Tutte le mie note') : dove.tipo === 'private' ? t('Solo private')
    : dove.tipo === 'approvare' ? t('Da approvare') : dove.tipo === 'materia' ? nomeMateria(dove.id) : dove.tipo === 'cartella' ? (cartella?.name ?? t('Cartella'))
    : dove.percorso);
  const sottocartelle = $derived(dove.tipo === 'materia' ? note.cartelle.filter((c) => c.tag_id === dove.id && !c.parent_id)
    : dove.tipo === 'cartella' ? note.cartelle.filter((c) => c.parent_id === dove.id) : []);
  const nuova = $derived(`#/nota/nuova${luogo ? `~${encodeURIComponent(scriviLuogo(luogo))}` : ''}`);

  const link = (l: Luogo) => `#/note/${encodeURIComponent(scriviLuogo(l))}`;
  const qui = (l: Luogo) => scriviLuogo(l) === scriviLuogo(dove);

  let sblocco = $state(false);

  // --- Cartelle della classe ---
  let foglio = $state<{ id: string | null; nome: string; gruppo: string } | null>(null);
  let conferma = $state(false);
  let errore = $state('');
  let occupato = $state(false);
  function nuovaCartella() { foglio = { id: null, nome: '', gruppo: cartella?.group_id ?? gruppi[0]?.id ?? '' }; conferma = false; errore = ''; }
  function rinomina() { foglio = { id: cartella!.id, nome: cartella!.name, gruppo: cartella!.group_id }; conferma = false; errore = ''; }
  async function esegui(op: () => Promise<unknown>, fatto: string) {
    errore = ''; occupato = true;
    try { await op(); await aggiorna(); foglio = null; avvisa(fatto); } catch (e) { errore = messaggio(e); } finally { occupato = false; }
  }
  function salvaCartella(ev: SubmitEvent) {
    ev.preventDefault();
    const f = foglio!;
    const materia = cartella ? cartella.tag_id : dove.tipo === 'materia' ? dove.id : null;
    void esegui(() => (f.id ? api.rinominaCartellaNote(f.id, f.nome) : api.creaCartellaNote({ group_id: f.gruppo, tag_id: materia, parent_id: cartella?.id ?? null, name: f.nome })), t('Salvato.'));
  }
  function eliminaCartella() {
    const c = cartella!;
    void esegui(async () => {
      await api.eliminaCartellaNote(c.id);
      location.replace(link(c.parent_id ? { tipo: 'cartella', id: c.parent_id } : { tipo: 'materia', id: c.tag_id }));
    }, t('Eliminato: {nome}.', { nome: c.name }));
  }

  const anteprima = (s: string) => testoSemplice(s).slice(0, 120);
</script>

{#snippet ramo(l: Luogo, nome: string, quanti: number, livello: number, tinta?: string)}
  <a href={link(l)} class="ramo" aria-current={luogo && qui(l) ? 'page' : undefined} class:scelto={!luogo && qui(l)} style:padding-left="{livello * 18}px">
    {#if tinta}<i class="quadratino grande" style:background={tinta}></i>{/if}
    <span class="etichetta">{nome}</span>
    {#if quanti}<span class="dato tenue">{quanti}</span>{/if}
  </a>
{/snippet}

<div class="schermata con-menu note" class:aperto={!!luogo}>
  <header>
    <h1>{t('Note')}</h1>
    <a href={nuova} class="pulsante pieno"><Icona nome="piu" size={18} spessore={1.8} />{t('Nuova nota')}</a>
  </header>

  <input type="search" class="cerca" bind:value={cerca} placeholder={t('Cerca nelle note')} aria-label={t('Cerca nelle note')} />

  <div class="colonne" class:cercando={!!cerca.trim()}>
    <nav aria-label={t('Cartelle')} class="albero">
      <h2 class="dato occhiello"><span>{t('Le mie note')}</span></h2>
      {@render ramo({ tipo: 'mie' }, t('Tutte le mie note'), quante({ tipo: 'mie' }), 0)}
      {@render ramo({ tipo: 'private' }, t('Solo private'), quante({ tipo: 'private' }), 0)}
      {#each personali as r (r.percorso)}
        {@render ramo({ tipo: 'personale', percorso: r.percorso }, r.nome, r.quante, r.livello + 1)}
      {/each}
      {#if approvare}{@render ramo({ tipo: 'approvare' }, t('Da approvare'), approvare, 0)}{/if}

      <h2 class="dato occhiello"><span>{t('Materie')}</span></h2>
      {#each materie as m (m.id)}
        {@render ramo({ tipo: 'materia', id: m.id }, m.name, quante({ tipo: 'materia', id: m.id }), 0, m.color)}
        {#each alberoCartelle(note.cartelle, m.id) as c (c.id)}
          {@render ramo({ tipo: 'cartella', id: c.id }, c.name, quante({ tipo: 'cartella', id: c.id }), c.livello + 1)}
        {/each}
      {/each}
      {#if senzaMateria}
        {@render ramo({ tipo: 'materia', id: null }, t('Senza materia'), quante({ tipo: 'materia', id: null }), 0)}
        {#each alberoCartelle(note.cartelle, null) as c (c.id)}
          {@render ramo({ tipo: 'cartella', id: c.id }, c.name, quante({ tipo: 'cartella', id: c.id }), c.livello + 1)}
        {/each}
      {/if}
    </nav>

    <section class="contenuto" aria-label={titolo}>
      {#if luogo && !cerca.trim()}<a href="#/note" class="torna"><Icona nome="sinistra" size={20} />{t('Cartelle')}</a>{/if}
      <div class="intesta">
        <h2>{titolo}</h2>
        <select class="sottile" bind:value={ordine} aria-label={t('Ordina per')}>
          <option value="recenti">{t('Più recenti')}</option>
          <option value="titolo">{t('Titolo')}</option>
        </select>
      </div>

      {#if !cerca.trim() && gestisce && (dove.tipo === 'materia' || dove.tipo === 'cartella')}
        <div class="comandi">
          <button type="button" class="collegamento" disabled={!app.online || !gruppi.length} onclick={nuovaCartella}>{t('Nuova cartella')}</button>
          {#if cartella}<button type="button" class="collegamento" disabled={!app.online} onclick={rinomina}>{t('Modifica cartella')}</button>{/if}
        </div>
      {/if}

      {#if !cerca.trim() && sottocartelle.length}
        <ul class="sotto">
          {#each sottocartelle as c (c.id)}<li><a class="scelta" href={link({ tipo: 'cartella', id: c.id })}><Icona nome="cartella" size={16} />{c.name}</a></li>{/each}
        </ul>
      {/if}

      {#if note.bloccate && (dove.tipo === 'mie' || dove.tipo === 'private')}
        <p class="riquadro">{note.bloccate === 1 ? t('Una nota privata bloccata') : t('{n} note private bloccate', { n: note.bloccate })}</p>
      {/if}
      {#if !app.sbloccato && (dove.tipo === 'mie' || dove.tipo === 'private')}
        <button type="button" class="pulsante" onclick={() => (sblocco = true)}><Icona nome="lucchetto" size={18} />{t('Sblocca le note private')}</button>
      {/if}

      <ul class="righe">
        {#each elenco as v (v.chiave)}
          <li>
            <a href="#/nota/{v.chiave}">
              <span class="dato testa">
                <span class="materia"><i class="quadratino" style:background={colore(app.meta, v.materia)}></i>{nomeMateria(v.materia)}</span>
                <span class="tenue">{dataBreve(daSecondi(v.quando))}</span>
              </span>
              <span class="nome">{v.titolo || t('Senza titolo')}</span>
              {#if v.corpo}<span class="anteprima">{anteprima(v.corpo)}</span>{/if}
              <span class="chi">
                {#if v.genere === 'personale'}
                  <Icona nome="lucchetto" size={14} />{t('Privata')}{#if v.errore} · <strong>{v.errore}</strong>{:else if v.attesa} · {t('da inviare')}{/if}
                {:else}
                  {v.nota.author}{#if !v.nota.published} · <strong>{v.nota.draft?.status === 'changes' ? t('Modifiche richieste') : t('In attesa di approvazione')}</strong>
                  {:else if v.nota.draft} · <strong>{v.nota.draft.status === 'changes' ? t('Modifiche richieste') : t('Modifica in attesa')}</strong>{/if}
                {/if}
              </span>
            </a>
          </li>
        {:else}
          <li class="vuoto">{!note.pronte ? t('Caricamento…') : cerca.trim() ? t('Nessuna nota trovata.') : t('Qui non ci sono ancora note.')}</li>
        {/each}
      </ul>
    </section>
  </div>
</div>

<Sblocco riga={false} bind:aperto={sblocco} />

{#if foglio}
  <Foglio titolo={conferma ? t('Eliminare {nome}?', { nome: cartella?.name ?? '' }) : foglio.id ? t('Modifica cartella') : t('Nuova cartella')} onclose={() => (foglio = null)}>
    {#if conferma}
      <p class="lede">{t('Le note e le cartelle che contiene salgono di un livello: non si cancella nessun appunto.')}</p>
      {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
      <button type="button" class="pulsante pieno grande" disabled={occupato} onclick={eliminaCartella}>{t('Elimina la cartella')}</button>
    {:else}
      <form onsubmit={salvaCartella}>
        <label class="campo"><span class="dato tenue">{t('Nome')}</span><input bind:value={foglio.nome} required maxlength="60" autocomplete="off" /></label>
        {#if !foglio.id && !cartella && gruppi.length > 1}
          <label class="campo"><span class="dato tenue">{t('Gruppo')}</span><select bind:value={foglio.gruppo}>{#each gruppi as g (g.id)}<option value={g.id}>{g.name}</option>{/each}</select></label>
        {/if}
        {#if errore}<p class="errore" role="alert">{errore}</p>{/if}
        <button type="submit" class="pulsante pieno grande" disabled={occupato}>{t('Salva')}</button>
        {#if foglio.id}<button type="button" class="collegamento" onclick={() => (conferma = true)}>{t('Elimina la cartella')}</button>{/if}
      </form>
    {/if}
  </Foglio>
{/if}

<style>
  header { display: flex; align-items: flex-end; justify-content: space-between; gap: 12px; }
  h1 { font-size: var(--t-6xl); line-height: .9; }
  .cerca { min-height: 44px; width: 100%; border: 0; border-bottom: 1px solid var(--inchiostro); border-radius: 0; background: transparent; font-size: var(--t-l); }
  .colonne { display: flex; flex-direction: column; min-width: 0; }
  /* Sul telefono si vede una cosa alla volta: le cartelle, oppure quello che c'è nella cartella aperta. */
  .contenuto { display: none; flex-direction: column; gap: 8px; min-width: 0; }
  .albero { display: flex; flex-direction: column; min-width: 0; }
  .aperto .albero, .cercando .albero { display: none; }
  .aperto .contenuto, .cercando .contenuto { display: flex; }
  .albero h2 { margin-top: 12px; }
  .ramo { display: flex; align-items: center; gap: 8px; min-height: 44px; border-bottom: 1px solid var(--filetto); font-size: var(--t-b); }
  .ramo[aria-current='page'] { font-weight: 600; border-bottom-color: var(--inchiostro); }
  .etichetta { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .intesta { display: flex; align-items: flex-end; justify-content: space-between; gap: 12px; }
  .intesta h2 { font-size: var(--t-4xl); line-height: 1; min-width: 0; overflow-wrap: anywhere; }
  .intesta select { flex: none; border: 0; min-height: 36px; font-size: var(--t-s); color: var(--inchiostro); }
  .comandi { display: flex; flex-wrap: wrap; gap: 0 16px; }
  ul { list-style: none; }
  .sotto { display: flex; flex-wrap: wrap; gap: 8px; }
  .righe { border-top: 1px solid var(--inchiostro); }
  .righe li { border-bottom: 1px solid var(--filetto); }
  .righe a { display: flex; flex-direction: column; gap: 4px; padding: 12px 0; min-width: 0; }
  .testa { display: flex; justify-content: space-between; gap: 8px; }
  .materia { display: flex; align-items: center; gap: 6px; }
  .nome { font-family: var(--font-titoli); font-size: var(--t-2xl); line-height: 1.08; overflow-wrap: anywhere; }
  .anteprima { font-size: var(--t-s); color: var(--inchiostro-2); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
  .chi { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; font-size: var(--t-s); color: var(--attenuato); }
  .chi strong { font-weight: 600; color: var(--accento); }
  .vuoto { padding: 18px 0; font-size: var(--t-m); color: var(--attenuato); }
  form { display: flex; flex-direction: column; gap: 16px; }
  @media (min-width: 900px) {
    .schermata.note { max-width: 1040px; }
    .colonne { display: grid; grid-template-columns: 250px minmax(0, 1fr); gap: 32px; align-items: start; }
    .colonne .albero, .colonne .contenuto { display: flex; }
    .albero h2:first-child { margin-top: 0; }
    .ramo { min-height: 38px; font-size: var(--t-m); }
    .ramo.scelto { font-weight: 600; border-bottom-color: var(--inchiostro); }
    .torna { display: none; }
  }
</style>
