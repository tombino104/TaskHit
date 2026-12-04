<!-- L'editor delle note: si vede il testo già formattato, sotto resta markdown. In sola lettura è lo stesso
     documento senza barra, così una nota si legge esattamente come si è scritta. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import { baseKeymap, chainCommands, exitCode, lift, setBlockType, toggleMark, wrapIn } from 'prosemirror-commands';
  import { history, redo, undo } from 'prosemirror-history';
  import { inputRules, textblockTypeInputRule, wrappingInputRule } from 'prosemirror-inputrules';
  import { keymap } from 'prosemirror-keymap';
  import type { Mark, MarkType, NodeType } from 'prosemirror-model';
  import { liftListItem, sinkListItem, splitListItem, wrapInList } from 'prosemirror-schema-list';
  import { EditorState, type Command } from 'prosemirror-state';
  import { EditorView } from 'prosemirror-view';
  import 'prosemirror-view/style/prosemirror.css';
  import { t } from '../i18n';
  import Icona from './Icona.svelte';
  import { COLORI, EVIDENZIATORI, indirizzoSicuro, leggi, schema, scrivi } from '../note/markdown';

  let { valore, modifica = false, etichetta = '', onchange }: { valore: string; modifica?: boolean; etichetta?: string; onchange?: (markdown: string) => void } = $props();

  const n = schema.nodes as Record<string, NodeType>;
  const m = schema.marks as Record<string, MarkType>;

  let vista: EditorView | undefined;
  /** L'ultimo testo uscito dall'editor: quello che torna indietro non va ricaricato. */
  let mio = '';
  let attivi = $state({ blocco: 'p', segni: new Set<string>() });
  let pannello = $state<'' | 'evidenzia' | 'colore' | 'link'>('');
  let indirizzo = $state('');
  let erroreLink = $state(false);

  const righe = inputRules({
    rules: [
      textblockTypeInputRule(/^(#{1,3})\s$/, n.heading!, (x) => ({ level: x[1]!.length })),
      wrappingInputRule(/^\s*([-*])\s$/, n.bullet_list!, { tight: true }),
      wrappingInputRule(/^(\d+)\.\s$/, n.ordered_list!, (x) => ({ order: Number(x[1]), tight: true })),
      wrappingInputRule(/^\s*>\s$/, n.blockquote!),
      textblockTypeInputRule(/^```$/, n.code_block!),
    ],
  });
  const aCapo: Command = chainCommands(exitCode, (stato, invia) => {
    invia?.(stato.tr.replaceSelectionWith(n.hard_break!.create()).scrollIntoView());
    return true;
  });
  const estensioni = [
    righe,
    keymap({
      'Mod-z': undo, 'Shift-Mod-z': redo, 'Mod-y': redo,
      'Mod-b': toggleMark(m.strong!), 'Mod-i': toggleMark(m.em!), 'Mod-e': toggleMark(m.code!),
      'Shift-Enter': aCapo,
      Enter: splitListItem(n.list_item!), Tab: sinkListItem(n.list_item!), 'Shift-Tab': liftListItem(n.list_item!),
    }),
    keymap(baseKeymap),
    history(),
  ];
  const nuovoStato = (markdown: string) => EditorState.create({ doc: leggi(markdown), plugins: estensioni });

  function guarda(stato: EditorState) {
    const sel = stato.selection;
    const { from, to, empty } = sel;
    const inizio = sel.$from;
    const segni = new Set<string>();
    for (const [nome, tipo] of Object.entries(m)) {
      if (empty ? tipo.isInSet(stato.storedMarks ?? inizio.marks()) : stato.doc.rangeHasMark(from, to, tipo)) segni.add(nome);
    }
    let blocco = inizio.parent.type === n.heading ? `h${inizio.parent.attrs.level}` : inizio.parent.type === n.code_block ? 'codice' : 'p';
    for (let i = inizio.depth; i > 0; i--) {
      const tipo = inizio.node(i).type;
      if (tipo === n.bullet_list) { blocco = 'punti'; break; }
      if (tipo === n.ordered_list) { blocco = 'numeri'; break; }
      if (tipo === n.blockquote) { blocco = 'citazione'; break; }
    }
    attivi = { blocco, segni };
  }

  function monta(nodo: HTMLElement) {
    const inizio = untrack(() => valore);
    mio = inizio;
    vista = new EditorView(nodo, {
      state: nuovoStato(inizio),
      editable: () => modifica,
      attributes: () => ({ class: 'testo-nota', ...(modifica ? { role: 'textbox', 'aria-multiline': 'true', 'aria-label': etichetta } : {}) }),
      dispatchTransaction(this: EditorView, tr) {
        const stato = this.state.apply(tr);
        this.updateState(stato);
        guarda(stato);
        if (tr.docChanged) { mio = scrivi(stato.doc); onchange?.(mio); }
      },
    });
    guarda(vista.state);
    return () => { vista?.destroy(); vista = undefined; };
  }

  // Il testo cambiato da fuori (sincronizzazione, bozza ripresa) si ricarica; quello scritto qui no.
  $effect(() => {
    const nuovo = valore;
    if (!vista || nuovo === mio) return;
    mio = nuovo;
    vista.updateState(nuovoStato(nuovo));
    guarda(vista.state);
  });
  $effect(() => { void modifica; vista?.setProps({ editable: () => modifica }); });

  function esegui(comando: Command) {
    if (!vista) return;
    comando(vista.state, vista.dispatch, vista);
    vista.focus();
  }
  function stile(blocco: string) {
    esegui(blocco === 'p' ? setBlockType(n.paragraph!) : blocco === 'codice' ? setBlockType(n.code_block!) : setBlockType(n.heading!, { level: Number(blocco[1]) }));
  }
  function elenco(tipo: NodeType, nome: string) {
    esegui(attivi.blocco === nome ? liftListItem(n.list_item!) : wrapInList(tipo, { tight: true }));
  }
  const citazione = () => esegui(attivi.blocco === 'citazione' ? lift : wrapIn(n.blockquote!));

  /** Mette il segno (cambiandone il colore se c'è già), oppure lo toglie con `attrs` nullo. */
  function segna(tipo: MarkType, attrs: Record<string, string> | null) {
    esegui((stato, invia) => {
      const { from, to, empty } = stato.selection;
      const segno: Mark | null = attrs ? tipo.create(attrs) : null;
      const tr = stato.tr;
      if (empty) { if (segno) tr.addStoredMark(segno); else tr.removeStoredMark(tipo); }
      else { tr.removeMark(from, to, tipo); if (segno) tr.addMark(from, to, segno); }
      invia?.(tr);
      return true;
    });
    pannello = '';
  }

  function apriLink() {
    if (pannello === 'link') { pannello = ''; return; }
    const stato = vista!.state;
    const sel = stato.selection;
    const { from, to, empty } = sel;
    const inizio = sel.$from;
    let attuale = (empty ? m.link!.isInSet(inizio.marks()) : undefined)?.attrs.href ?? '';
    if (!empty) stato.doc.nodesBetween(from, to, (x) => { attuale ||= m.link!.isInSet(x.marks)?.attrs.href ?? ''; });
    indirizzo = attuale; erroreLink = false; pannello = 'link';
  }
  function mettiLink(ev: SubmitEvent) {
    ev.preventDefault();
    let href = indirizzo.trim();
    if (href && !/^[a-z][a-z+.-]*:|^#\//i.test(href)) href = `https://${href}`;
    if (href && !indirizzoSicuro(href)) { erroreLink = true; return; }
    const { empty } = vista!.state.selection;
    if (empty && href) {
      esegui((stato, invia) => { invia?.(stato.tr.replaceSelectionWith(schema.text(href, [m.link!.create({ href })]), false)); return true; });
      pannello = '';
    } else segna(m.link!, href ? { href } : null);
  }

  const NOMI_COLORI: Record<string, string> = { giallo: t('Giallo'), verde: t('Verde'), azzurro: t('Azzurro'), rosa: t('Rosa'), rosso: t('Rosso'), blu: t('Blu'), viola: t('Viola') };
  /** Premere un pulsante non deve togliere la selezione dal testo. */
  const tieni = (e: Event) => e.preventDefault();
</script>

{#snippet bottone(nome: string, segno: string, premuto: boolean, fai: () => void, classe = '', icona?: 'indietro' | 'rifai')}
  <button type="button" class={classe} aria-label={nome} title={nome} aria-pressed={premuto} onpointerdown={tieni} onclick={fai}>{#if icona}<Icona nome={icona} size={20} />{:else}{segno}{/if}</button>
{/snippet}

<div class="editor" class:modifica>
  {#if modifica}
    <div class="barra">
      <div class="strumenti" role="toolbar" aria-label={t('Formattazione')}>
        <select class="sottile" aria-label={t('Stile del paragrafo')} value={['h1', 'h2', 'h3', 'codice'].includes(attivi.blocco) ? attivi.blocco : 'p'} onchange={(e) => stile(e.currentTarget.value)}>
          <option value="p">{t('Testo')}</option>
          <option value="h1">{t('Titolo')}</option>
          <option value="h2">{t('Sottotitolo')}</option>
          <option value="h3">{t('Paragrafo')}</option>
          <option value="codice">{t('Codice')}</option>
        </select>
        {@render bottone(t('Grassetto'), 'G', attivi.segni.has('strong'), () => esegui(toggleMark(m.strong!)), 'forte')}
        {@render bottone(t('Corsivo'), 'C', attivi.segni.has('em'), () => esegui(toggleMark(m.em!)), 'corsivo')}
        {@render bottone(t('Barrato'), 'S', attivi.segni.has('barrato'), () => esegui(toggleMark(m.barrato!)), 'barrato')}
        {@render bottone(t('Evidenzia'), '▬', attivi.segni.has('evidenzia'), () => (pannello = pannello === 'evidenzia' ? '' : 'evidenzia'), 'evidenziatore')}
        {@render bottone(t('Colore del testo'), 'A', attivi.segni.has('colore'), () => (pannello = pannello === 'colore' ? '' : 'colore'), 'tinta')}
        {@render bottone(t('Elenco puntato'), '•≡', attivi.blocco === 'punti', () => elenco(n.bullet_list!, 'punti'))}
        {@render bottone(t('Elenco numerato'), '1≡', attivi.blocco === 'numeri', () => elenco(n.ordered_list!, 'numeri'))}
        {@render bottone(t('Citazione'), '❝', attivi.blocco === 'citazione', citazione)}
        {@render bottone(t('Collegamento'), '↗', attivi.segni.has('link'), apriLink)}
        {@render bottone(t('Annulla l’ultima scrittura'), '', false, () => esegui(undo), 'icona', 'indietro')}
        {@render bottone(t('Ripeti'), '', false, () => esegui(redo), 'icona', 'rifai')}
      </div>
      {#if pannello === 'evidenzia' || pannello === 'colore'}
        {@const evidenzia = pannello === 'evidenzia'}
        <div class="colori">
          {#each evidenzia ? EVIDENZIATORI : COLORI as c (c)}
            <button type="button" class="campione" data-tinta={c} class:sfondo={evidenzia} aria-label={NOMI_COLORI[c]} title={NOMI_COLORI[c]} onpointerdown={tieni}
              onclick={() => segna(evidenzia ? m.evidenzia! : m.colore!, { colore: c })}><span></span></button>
          {/each}
          <button type="button" class="collegamento" onpointerdown={tieni} onclick={() => segna(evidenzia ? m.evidenzia! : m.colore!, null)}>{t('Togli')}</button>
        </div>
      {:else if pannello === 'link'}
        <form class="link" onsubmit={mettiLink}>
          <input type="text" bind:value={indirizzo} placeholder="https://…" aria-label={t('Indirizzo del collegamento')} autocomplete="off" autocapitalize="off" />
          <button type="submit" class="collegamento">{indirizzo.trim() ? t('Metti') : t('Togli')}</button>
        </form>
        {#if erroreLink}<p class="errore" role="alert">{t('Sono ammessi solo indirizzi web o di posta.')}</p>{/if}
      {/if}
    </div>
  {/if}
  <div {@attach monta}></div>
</div>

<style>
  .editor { display: flex; flex-direction: column; min-width: 0; }
  .barra { position: sticky; top: 0; z-index: 5; background: var(--sfondo); border-top: 1px solid var(--inchiostro); border-bottom: 1px solid var(--filetto); padding: 4px 0; }
  .strumenti { display: flex; flex-wrap: wrap; align-items: center; gap: 2px; }
  .strumenti select { flex: none; min-height: 40px; border: 0; font-size: var(--t-m); color: var(--inchiostro); }
  .strumenti button { flex: none; min-width: 40px; height: 40px; padding: 0 6px; font-size: var(--t-l); }
  .strumenti button[aria-pressed='true'] { background: var(--inchiostro); color: var(--sfondo); }
  .strumenti :global(.icona) { display: inline-flex; align-items: center; justify-content: center; }
  .forte { font-weight: 700; }
  .corsivo { font-style: italic; font-family: var(--font-titoli); font-size: var(--t-xl); }
  .barrato { text-decoration: line-through; }
  .tinta { text-decoration: underline; text-decoration-color: var(--accento); text-decoration-thickness: 3px; text-underline-offset: 4px; }
  .colori { display: flex; align-items: center; gap: 4px; padding-top: 4px; }
  .campione { width: 44px; height: 44px; display: flex; align-items: center; justify-content: center; }
  .campione span { width: 26px; height: 26px; border-radius: 50%; background: var(--tinta); border: 1px solid var(--filetto); }
  .link { display: flex; align-items: center; gap: 12px; padding-top: 4px; }
  .link input { flex: 1; min-width: 0; min-height: 40px; border: 0; border-bottom: 1px solid var(--inchiostro); border-radius: 0; background: transparent; font-size: var(--t-l); }

  [data-tinta='rosso'] { --tinta: #C62828; }
  [data-tinta='blu'] { --tinta: #1F55C7; }
  [data-tinta='verde'] { --tinta: #1E7B3C; }
  [data-tinta='viola'] { --tinta: #7B3FB5; }
  .sfondo[data-tinta='giallo'] { --tinta: #FFE66B; }
  .sfondo[data-tinta='verde'] { --tinta: #B7EFA8; }
  .sfondo[data-tinta='azzurro'] { --tinta: #ADE3F7; }
  .sfondo[data-tinta='rosa'] { --tinta: #FFC4DC; }

  .editor :global(.testo-nota) { outline: none; font-size: var(--t-l); line-height: 1.6; overflow-wrap: anywhere; padding: 12px 0; }
  .modifica :global(.testo-nota) { min-height: 45dvh; border-bottom: 1px solid var(--filetto); }
  .editor :global(.testo-nota > * + *) { margin-top: .7em; }
  .editor :global(.testo-nota :is(h1, h2, h3)) { font-family: var(--font-titoli); font-weight: 400; line-height: 1.1; }
  .editor :global(.testo-nota h1) { font-size: var(--t-4xl); }
  .editor :global(.testo-nota h2) { font-size: var(--t-3xl); }
  .editor :global(.testo-nota h3) { font-size: var(--t-2xl); }
  .editor :global(.testo-nota :is(ul, ol)) { padding-left: 1.4em; }
  .editor :global(.testo-nota ul) { list-style: disc; }
  .editor :global(.testo-nota ol) { list-style: decimal; }
  .editor :global(.testo-nota li p) { margin: 0; }
  .editor :global(.testo-nota blockquote) { margin-left: 0; margin-right: 0; padding-left: 12px; border-left: 3px solid var(--inchiostro); color: var(--inchiostro-2); }
  .editor :global(.testo-nota pre) { padding: 10px 12px; background: var(--superficie); border: 1px solid var(--filetto); font-family: var(--font-dati); font-size: var(--t-m); white-space: pre-wrap; }
  .editor :global(.testo-nota code) { font-family: var(--font-dati); font-size: .9em; }
  .editor :global(.testo-nota a) { color: var(--accento); text-decoration: underline; }
  .editor :global(.testo-nota hr) { border: 0; border-top: 1px solid var(--inchiostro); }
  /* Le evidenziature hanno colori chiari in ogni tema: sopra, il testo resta scuro. */
  .editor :global(.testo-nota mark) { color: #17171B; padding: 0 2px; background: #FFE66B; }
  .editor :global(.testo-nota mark :is(a, span)) { color: inherit; }
  .editor :global(.testo-nota mark.ev-verde) { background: #B7EFA8; }
  .editor :global(.testo-nota mark.ev-azzurro) { background: #ADE3F7; }
  .editor :global(.testo-nota mark.ev-rosa) { background: #FFC4DC; }
  .editor :global(.testo-nota span[data-colore='rosso']) { color: #C62828; }
  .editor :global(.testo-nota span[data-colore='blu']) { color: #1F55C7; }
  .editor :global(.testo-nota span[data-colore='verde']) { color: #1E7B3C; }
  .editor :global(.testo-nota span[data-colore='viola']) { color: #7B3FB5; }
  :global(:root[data-tipo='scuro']) .editor :global(.testo-nota span[data-colore='rosso']) { color: #FF8A80; }
  :global(:root[data-tipo='scuro']) .editor :global(.testo-nota span[data-colore='blu']) { color: #8FB4FF; }
  :global(:root[data-tipo='scuro']) .editor :global(.testo-nota span[data-colore='verde']) { color: #8BE0A4; }
  :global(:root[data-tipo='scuro']) .editor :global(.testo-nota span[data-colore='viola']) { color: #CFA8F5; }
  :global(:root[data-tipo='scuro']) [data-tinta='rosso']:not(.sfondo) { --tinta: #FF8A80; }
  :global(:root[data-tipo='scuro']) [data-tinta='blu']:not(.sfondo) { --tinta: #8FB4FF; }
  :global(:root[data-tipo='scuro']) [data-tinta='verde']:not(.sfondo) { --tinta: #8BE0A4; }
  :global(:root[data-tipo='scuro']) [data-tinta='viola']:not(.sfondo) { --tinta: #CFA8F5; }
</style>
