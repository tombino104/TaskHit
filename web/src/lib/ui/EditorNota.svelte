<!-- L'editor delle note: si vede il testo già formattato, sotto resta markdown. In sola lettura è lo stesso
     documento senza barra, così una nota si legge esattamente come si è scritta. Sul computer la barra sta
     sopra il testo; sul telefono sta appena sopra la tastiera, finché si scrive. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import { baseKeymap, toggleMark } from 'prosemirror-commands';
  import { history, redo, undo } from 'prosemirror-history';
  import { keymap } from 'prosemirror-keymap';
  import { Slice, type MarkType, type Node } from 'prosemirror-model';
  import { EditorState, type Command } from 'prosemirror-state';
  import { addColumnAfter, addRowAfter, deleteColumn, deleteRow, deleteTable, tableEditing } from 'prosemirror-tables';
  import { EditorView, type NodeViewConstructor } from 'prosemirror-view';
  import 'prosemirror-view/style/prosemirror.css';
  import { t } from '../i18n';
  import Icona, { type NomeIcona } from './Icona.svelte';
  import { COLORI, EVIDENZIATORI, indirizzoSicuro, leggi, RICHIAMI, schema, scrivi } from '../note/markdown';
  import { blocco, comandoBarra, contesto, elenco, m, n, pulisciFormato, regole, riquadro, rientra, rigaInFondo, segno, serveRiga, sporgi, tasti, togliRiquadro, type Contesto } from '../note/comandi';

  let { valore, modifica = false, etichetta = '', onchange }: { valore: string; modifica?: boolean; etichetta?: string; onchange?: (markdown: string) => void } = $props();

  /** Senza mouse la tastiera è sullo schermo: la barra le sta appoggiata sopra. */
  const tocco = window.matchMedia?.('(hover: none) and (pointer: coarse)').matches ?? false;

  let vista: EditorView | undefined;
  /** L'ultimo testo uscito dall'editor: quello che torna indietro non va ricaricato. */
  let mio = '';
  let dove = $state<Contesto>({ blocco: 'p', segni: new Set(), tabella: false, richiamo: null, elenco: false });
  let pannello = $state<'' | 'stile' | 'blocchi' | 'evidenzia' | 'colore' | 'link'>('');
  let indirizzo = $state('');
  let erroreLink = $state(false);
  let aFuoco = $state(false);

  const NOMI_COLORI: Record<string, string> = { giallo: t('Giallo'), verde: t('Verde'), azzurro: t('Azzurro'), rosa: t('Rosa'), rosso: t('Rosso'), blu: t('Blu'), viola: t('Viola') };
  const NOMI_RICHIAMI: Record<string, string> = { note: t('Nota'), tip: t('Consiglio'), important: t('Importante'), warning: t('Attenzione'), question: t('Domanda'), example: t('Esempio') };

  interface Voce { id: string; nome: string; icona?: NomeIcona; segno?: string }
  const INSERTI: Voce[] = [
    { id: 'compiti', nome: t('Cose da fare'), icona: 'compiti' },
    { id: 'punti', nome: t('Elenco puntato'), icona: 'elenco' },
    { id: 'numeri', nome: t('Elenco numerato'), icona: 'numerato' },
    { id: 'tabella', nome: t('Tabella'), icona: 'tabella' },
    { id: 'riquadro', nome: t('Riquadro'), icona: 'riquadro' },
    { id: 'citazione', nome: t('Citazione'), segno: '❝' },
    { id: 'codice', nome: t('Codice'), icona: 'codice' },
    { id: 'linea', nome: t('Linea di separazione'), icona: 'linea' },
  ];
  const STILI: Voce[] = [
    { id: 'p', nome: t('Testo'), segno: 'T' },
    { id: 'h1', nome: t('Titolo'), segno: 'H1' },
    { id: 'h2', nome: t('Sottotitolo'), segno: 'H2' },
    { id: 'h3', nome: t('Paragrafo'), segno: 'H3' },
    { id: 'codice', nome: t('Codice'), segno: '‹›' },
  ];

  // --- Il menu di «/» ---
  let barra = $state<{ voci: Voce[]; scelta: number; da: number; a: number; x: number; y: number } | null>(null);
  /** Chiuso con Esc: non si riapre finché si resta su quel comando. */
  let rifiutato = -1;
  function guardaBarra() {
    const c = vista && modifica ? comandoBarra(vista.state) : null;
    if (!c) { barra = null; rifiutato = -1; return; }
    const cerca = c.cerca.toLocaleLowerCase();
    const voci = [...INSERTI, ...STILI.slice(1, 4)].filter((v) => v.nome.toLocaleLowerCase().includes(cerca));
    if (!voci.length || rifiutato === c.da) { barra = null; return; }
    let x = 0, y = 0;
    if (!tocco) {
      try {
        const punto = vista!.coordsAtPos(c.da);
        const cornice = (vista!.dom.closest('.editor') as HTMLElement).getBoundingClientRect();
        x = punto.left - cornice.left; y = punto.bottom - cornice.top + 4;
      } catch { /* non ancora disegnato */ }
    }
    barra = { voci, scelta: Math.min(barra?.scelta ?? 0, voci.length - 1), da: c.da, a: c.a, x, y };
  }
  function scegliBarra(id: string) {
    if (!vista || !barra) return;
    vista.dispatch(vista.state.tr.delete(barra.da, barra.a));
    esegui(blocco(id));
  }
  function tastoBarra(e: KeyboardEvent): boolean {
    if (!barra) return false;
    const quante = barra.voci.length;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') barra.scelta = (barra.scelta + (e.key === 'ArrowDown' ? 1 : quante - 1)) % quante;
    else if (e.key === 'Enter' || e.key === 'Tab') scegliBarra(barra.voci[barra.scelta]!.id);
    else if (e.key === 'Escape') { rifiutato = barra.da; barra = null; }
    else return false;
    e.preventDefault();
    return true;
  }

  // --- Cose da fare e riquadri disegnati ---
  const vistaVoce: NodeViewConstructor = (nodo, editor, posizione) => {
    const li = document.createElement('li');
    if (nodo.attrs.fatto === null) return { dom: li, contentDOM: li, update: (x: Node) => x.type === n.list_item && x.attrs.fatto === null };
    const casella = Object.assign(document.createElement('input'), { type: 'checkbox', className: 'spunta', disabled: !modifica });
    casella.contentEditable = 'false';
    casella.setAttribute('aria-label', t('Fatto'));
    const dentro = Object.assign(document.createElement('div'), { className: 'voce' });
    li.append(casella, dentro);
    const mostra = (x: Node) => { casella.checked = x.attrs.fatto; li.dataset.fatto = x.attrs.fatto ? 'si' : 'no'; };
    mostra(nodo);
    // Toccare la casella non deve aprire la tastiera né spostare il cursore.
    casella.addEventListener('mousedown', (e) => e.preventDefault());
    casella.addEventListener('change', () => {
      const p = posizione();
      if (p !== undefined) editor.dispatch(editor.state.tr.setNodeMarkup(p, undefined, { fatto: casella.checked }));
    });
    return {
      dom: li, contentDOM: dentro,
      update: (x: Node) => { if (x.type !== n.list_item || x.attrs.fatto === null) return false; mostra(x); return true; },
      stopEvent: (e: Event) => e.target === casella,
      ignoreMutation: (x) => x.target === casella || (x.type === 'attributes' && x.target === li),
    };
  };
  const vistaRiquadro: NodeViewConstructor = (nodo) => {
    const dom = Object.assign(document.createElement('div'), { className: 'richiamo' });
    const mostra = (x: Node) => { const tipo = x.attrs.tipo as string; dom.dataset.richiamo = tipo; dom.dataset.nome = NOMI_RICHIAMI[tipo] ?? tipo; };
    mostra(nodo);
    return {
      dom, contentDOM: dom,
      update: (x: Node) => { if (x.type !== n.richiamo) return false; mostra(x); return true; },
      ignoreMutation: (x) => x.type === 'attributes' && x.target === dom,
    };
  };

  const estensioni = () => [
    regole,
    keymap({
      'Mod-z': undo, 'Shift-Mod-z': redo, 'Mod-y': redo,
      'Mod-b': toggleMark(m.strong!), 'Mod-i': toggleMark(m.em!), 'Mod-u': toggleMark(m.sottolineato!), 'Mod-e': toggleMark(m.code!),
      'Mod-Shift-h': toggleMark(m.evidenzia!, { colore: 'giallo' }),
      'Mod-Shift-7': elenco('numeri'), 'Mod-Shift-8': elenco('punti'), 'Mod-Shift-9': elenco('compiti'),
      'Mod-k': () => { apriLink(); return true; },
    }),
    keymap(tasti),
    keymap(baseKeymap),
    history(),
    tableEditing(),
    rigaInFondo,
  ];
  function nuovoStato(markdown: string) {
    let doc = leggi(markdown);
    if (modifica && serveRiga(doc)) doc = doc.copy(doc.content.addToEnd(n.paragraph!.create()));
    return EditorState.create({ doc, plugins: modifica ? estensioni() : [] });
  }

  /** Testo incollato che è chiaramente markdown (da Obsidian, da un file): diventa formattazione. */
  const SEMBRA = /^(#{1,3} |\s*[-*] |\s*\d+\. |> |\|.*\|\s*$|```)|\*\*[^*\n]+\*\*|==[^=\n]+==/m;

  function monta(nodo: HTMLElement) {
    const inizio = untrack(() => valore);
    mio = inizio;
    // Sul telefono la barra copre il fondo: il cursore si tiene più in alto.
    const margine = tocco ? { top: 60, bottom: 130, left: 0, right: 0 } : 40;
    vista = new EditorView(nodo, {
      state: untrack(() => nuovoStato(inizio)),
      editable: () => modifica,
      attributes: (stato): Record<string, string> => {
        if (!modifica) return { class: 'testo-nota' };
        const bianco = stato.doc.childCount === 1 && stato.doc.firstChild!.type === n.paragraph && !stato.doc.firstChild!.content.size;
        return { class: bianco ? 'testo-nota bianco' : 'testo-nota', style: `--aiuto: ${JSON.stringify(t('Scrivi qui…'))}`, role: 'textbox', 'aria-multiline': 'true', 'aria-label': etichetta };
      },
      nodeViews: { list_item: vistaVoce, richiamo: vistaRiquadro },
      scrollThreshold: margine,
      scrollMargin: margine,
      handleKeyDown: (_v, e) => tastoBarra(e),
      clipboardTextParser: (testo, punto, semplice) =>
        (!semplice && punto.parent.type === n.paragraph && SEMBRA.test(testo) ? Slice.maxOpen(leggi(testo).content) : null) as unknown as Slice,
      dispatchTransaction(this: EditorView, tr) {
        const stato = this.state.apply(tr);
        this.updateState(stato);
        dove = contesto(stato);
        if (tr.docChanged) { mio = scrivi(stato.doc); onchange?.(mio); }
        guardaBarra();
      },
    });
    dove = contesto(vista.state);
    return () => { vista?.destroy(); vista = undefined; };
  }

  // Il testo cambiato da fuori (sincronizzazione, bozza ripresa) si ricarica; quello scritto qui no.
  $effect(() => {
    const nuovo = valore;
    if (!vista || nuovo === mio) return;
    mio = nuovo;
    vista.updateState(untrack(() => nuovoStato(nuovo)));
    dove = contesto(vista.state);
  });

  // --- La barra sopra la tastiera ---
  /** Il bordo basso di quello che si vede, e se la tastiera è aperta. */
  let cima = $state(window.innerHeight);
  let tastiera = $state(false);
  $effect(() => {
    if (!tocco || !modifica || !aFuoco) return;
    const visto = window.visualViewport;
    const misura = () => {
      cima = Math.round(visto ? visto.offsetTop + visto.height : window.innerHeight);
      tastiera = !!visto && window.innerHeight - visto.height > 120;
    };
    misura();
    visto?.addEventListener('resize', misura);
    visto?.addEventListener('scroll', misura);
    window.addEventListener('scroll', misura, { passive: true });
    window.addEventListener('resize', misura);
    return () => {
      visto?.removeEventListener('resize', misura);
      visto?.removeEventListener('scroll', misura);
      window.removeEventListener('scroll', misura);
      window.removeEventListener('resize', misura);
    };
  });
  function lasciato(e: FocusEvent) {
    if ((e.currentTarget as HTMLElement).contains(e.relatedTarget as globalThis.Node | null)) return;
    aFuoco = false;
    if (tocco) { pannello = ''; barra = null; }
  }
  function chiudiTastiera() {
    pannello = '';
    (document.activeElement as HTMLElement | null)?.blur();
    aFuoco = false;
  }

  function esegui(comando: Command) {
    if (!vista) return;
    comando(vista.state, vista.dispatch, vista);
    vista.focus();
  }
  function scegli(id: string) { pannello = ''; esegui(blocco(id)); }
  function colora(tipo: MarkType, attrs: Record<string, string> | null) { esegui(segno(tipo, attrs)); pannello = ''; }
  const apri = (quale: 'stile' | 'blocchi' | 'evidenzia' | 'colore') => (pannello = pannello === quale ? '' : quale);

  function apriLink() {
    if (pannello === 'link') { pannello = ''; return; }
    const stato = vista!.state;
    const sel = stato.selection;
    const { from, to, empty } = sel;
    let attuale: string = (empty ? m.link!.isInSet(sel.$from.marks()) : undefined)?.attrs.href ?? '';
    if (!empty) stato.doc.nodesBetween(from, to, (x) => { attuale ||= m.link!.isInSet(x.marks)?.attrs.href ?? ''; });
    indirizzo = attuale; erroreLink = false; pannello = 'link';
  }
  function mettiLink(ev: SubmitEvent) {
    ev.preventDefault();
    let href = indirizzo.trim();
    if (href && !/^[a-z][a-z+.-]*:|^#\//i.test(href)) href = `https://${href}`;
    if (href && !indirizzoSicuro(href)) { erroreLink = true; return; }
    if (vista!.state.selection.empty && href) {
      esegui((stato, invia) => { invia?.(stato.tr.replaceSelectionWith(schema.text(href, [m.link!.create({ href })]), false)); return true; });
      pannello = '';
    } else colora(m.link!, href ? { href } : null);
  }

  /** Premere un pulsante non deve togliere la selezione dal testo, né chiudere la tastiera. */
  const tieni = (e: Event) => { if (!(e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement)) e.preventDefault(); };
</script>

{#snippet bottone(nome: string, premuto: boolean, fai: () => void, cosa: { segno?: string; icona?: NomeIcona; classe?: string })}
  <button type="button" class={cosa.classe} aria-label={nome} title={nome} aria-pressed={premuto} onclick={fai}>{#if cosa.icona}<Icona nome={cosa.icona} size={20} />{:else}{cosa.segno}{/if}</button>
{/snippet}

{#snippet segni()}
  {@render bottone(t('Grassetto'), dove.segni.has('strong'), () => esegui(toggleMark(m.strong!)), { segno: 'G', classe: 'forte' })}
  {@render bottone(t('Corsivo'), dove.segni.has('em'), () => esegui(toggleMark(m.em!)), { segno: 'C', classe: 'corsivo' })}
  {@render bottone(t('Sottolineato'), dove.segni.has('sottolineato'), () => esegui(toggleMark(m.sottolineato!)), { segno: 'S', classe: 'sottolineato' })}
  {@render bottone(t('Barrato'), dove.segni.has('barrato'), () => esegui(toggleMark(m.barrato!)), { segno: 'S', classe: 'barrato' })}
  {@render bottone(t('Evidenzia'), dove.segni.has('evidenzia'), () => apri('evidenzia'), { icona: 'evidenzia' })}
  {@render bottone(t('Colore del testo'), dove.segni.has('colore'), () => apri('colore'), { segno: 'A', classe: 'tinta' })}
{/snippet}
{#snippet minuti()}
  {@render bottone(t('Collegamento'), dove.segni.has('link'), apriLink, { icona: 'collega' })}
  {@render bottone(t('Codice nella riga'), dove.segni.has('code'), () => esegui(toggleMark(m.code!)), { icona: 'codice' })}
  {@render bottone(t('Apice'), dove.segni.has('apice'), () => esegui(toggleMark(m.apice!)), { segno: 'x²' })}
  {@render bottone(t('Pedice'), dove.segni.has('pedice'), () => esegui(toggleMark(m.pedice!)), { segno: 'x₂' })}
  {@render bottone(t('Togli la formattazione'), false, () => esegui(pulisciFormato), { icona: 'gomma' })}
{/snippet}
{#snippet elenchi()}
  {@render bottone(t('Cose da fare'), dove.blocco === 'compiti', () => esegui(elenco('compiti')), { icona: 'compiti' })}
  {@render bottone(t('Elenco puntato'), dove.blocco === 'punti', () => esegui(elenco('punti')), { icona: 'elenco' })}
  {@render bottone(t('Elenco numerato'), dove.blocco === 'numeri', () => esegui(elenco('numeri')), { icona: 'numerato' })}
  {@render bottone(t('Riduci il rientro'), false, () => esegui(sporgi), { icona: 'sporgi' })}
  {@render bottone(t('Aumenta il rientro'), false, () => esegui(rientra), { icona: 'rientra' })}
{/snippet}
{#snippet storia()}
  {@render bottone(t('Annulla l’ultima scrittura'), false, () => esegui(undo), { icona: 'indietro' })}
  {@render bottone(t('Ripeti'), false, () => esegui(redo), { icona: 'rifai' })}
{/snippet}

{#snippet voce(v: Voce, fai: () => void, scelta: boolean)}
  <button type="button" class="voce-menu" class:scelta onclick={fai}>
    <span class="simbolo">{#if v.icona}<Icona nome={v.icona} size={18} />{:else}{v.segno}{/if}</span>{v.nome}
  </button>
{/snippet}

{#snippet pannelli()}
  {#if pannello === 'evidenzia' || pannello === 'colore'}
    {@const evidenzia = pannello === 'evidenzia'}
    <div class="colori">
      {#each evidenzia ? EVIDENZIATORI : COLORI as c (c)}
        <button type="button" class="campione" data-tinta={c} class:sfondo={evidenzia} aria-label={NOMI_COLORI[c]} title={NOMI_COLORI[c]}
          onclick={() => colora(evidenzia ? m.evidenzia! : m.colore!, { colore: c })}><span></span></button>
      {/each}
      <button type="button" class="collegamento" onclick={() => colora(evidenzia ? m.evidenzia! : m.colore!, null)}>{t('Togli')}</button>
    </div>
  {:else if pannello === 'link'}
    <form class="link" onsubmit={mettiLink}>
      <input type="text" bind:value={indirizzo} placeholder="https://…" aria-label={t('Indirizzo del collegamento')} autocomplete="off" autocapitalize="off" />
      <button type="submit" class="collegamento">{indirizzo.trim() ? t('Metti') : t('Togli')}</button>
    </form>
    {#if erroreLink}<p class="errore" role="alert">{t('Sono ammessi solo indirizzi web o di posta.')}</p>{/if}
  {:else if pannello === 'blocchi' || pannello === 'stile'}
    <div class="menu">
      {#each pannello === 'blocchi' ? INSERTI : STILI as v (v.id)}{@render voce(v, () => scegli(v.id), pannello === 'stile' && dove.blocco === v.id)}{/each}
    </div>
  {:else if dove.tabella}
    <div class="contesto" role="toolbar" aria-label={t('Tabella')}>
      <button type="button" onclick={() => esegui(addRowAfter)}>{t('+ riga')}</button>
      <button type="button" onclick={() => esegui(addColumnAfter)}>{t('+ colonna')}</button>
      <button type="button" onclick={() => esegui(deleteRow)}>{t('− riga')}</button>
      <button type="button" onclick={() => esegui(deleteColumn)}>{t('− colonna')}</button>
      <button type="button" onclick={() => esegui(deleteTable)}>{t('Togli la tabella')}</button>
    </div>
  {:else if dove.richiamo}
    <div class="contesto" role="toolbar" aria-label={t('Riquadro')}>
      {#each RICHIAMI as tipo (tipo)}<button type="button" aria-pressed={dove.richiamo === tipo} onclick={() => esegui(riquadro(tipo))}>{NOMI_RICHIAMI[tipo]}</button>{/each}
      <button type="button" onclick={() => esegui(togliRiquadro)}>{t('Togli il riquadro')}</button>
    </div>
  {/if}
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="editor" class:modifica class:tocco class:scrive={tocco && modifica && aFuoco} onfocusin={() => (aFuoco = true)} onfocusout={lasciato}>
  {#if modifica && !tocco}
    <div class="barra alta" onpointerdown={tieni} onmousedown={tieni}>
      <div class="strumenti" role="toolbar" aria-label={t('Formattazione')}>
        <select class="sottile" aria-label={t('Stile del paragrafo')} value={STILI.some((v) => v.id === dove.blocco) ? dove.blocco : 'p'} onchange={(e) => scegli(e.currentTarget.value)}>
          {#each STILI as v (v.id)}<option value={v.id}>{v.nome}</option>{/each}
        </select>
        {@render segni()}
        {@render minuti()}
        <i class="stacco"></i>
        {@render elenchi()}
        <i class="stacco"></i>
        {@render bottone(t('Tabella'), dove.tabella, () => scegli('tabella'), { icona: 'tabella' })}
        {@render bottone(t('Riquadro'), !!dove.richiamo, () => scegli('riquadro'), { icona: 'riquadro' })}
        {@render bottone(t('Citazione'), dove.blocco === 'citazione', () => scegli('citazione'), { segno: '❝' })}
        {@render bottone(t('Linea di separazione'), false, () => scegli('linea'), { icona: 'linea' })}
        <i class="stacco"></i>
        {@render storia()}
      </div>
      {@render pannelli()}
    </div>
  {/if}
  <div {@attach monta}></div>
  {#if modifica && !tocco}<p class="aiuto">{t('Scrivi «/» su una riga vuota per inserire tabelle, riquadri ed elenchi.')}</p>{/if}
  {#if barra && !tocco}
    <div class="comparsa" role="listbox" aria-label={t('Inserisci')} tabindex="-1" style:left="min({barra.x}px, calc(100% - 240px))" style:top="{barra.y}px" onpointerdown={tieni} onmousedown={tieni}>
      {#each barra.voci as v, i (v.id)}{@render voce(v, () => scegliBarra(v.id), i === barra.scelta)}{/each}
    </div>
  {/if}
  {#if tocco && modifica && aFuoco}
    <div class="barra bassa" class:senza-tastiera={!tastiera} style:top="{cima}px" onpointerdown={tieni} onmousedown={tieni}>
      {#if barra}
        <div class="menu">{#each barra.voci as v (v.id)}{@render voce(v, () => scegliBarra(v.id), false)}{/each}</div>
      {:else}
        {@render pannelli()}
      {/if}
      <div class="riga">
        <div class="strumenti scorre" role="toolbar" aria-label={t('Formattazione')}>
          {@render bottone(t('Inserisci'), pannello === 'blocchi', () => apri('blocchi'), { icona: 'piu' })}
          {@render bottone(t('Stile del paragrafo'), pannello === 'stile', () => apri('stile'), { segno: 'Aa' })}
          {@render elenchi()}
          {@render segni()}
          {@render storia()}
          {@render minuti()}
        </div>
        <button type="button" class="giu" aria-label={t('Chiudi la tastiera')} title={t('Chiudi la tastiera')} onclick={chiudiTastiera}><Icona nome="tastiera" size={24} /></button>
      </div>
    </div>
  {/if}
</div>

<style>
  .editor { display: flex; flex-direction: column; min-width: 0; position: relative; }
  /* Mentre si scrive sul telefono resta spazio per far salire le ultime righe sopra la barra. */
  .editor.scrive { padding-bottom: 96px; }
  .barra { background: var(--sfondo); }
  .alta { position: sticky; top: 0; z-index: 5; border-top: 1px solid var(--inchiostro); border-bottom: 1px solid var(--filetto); padding: 4px 0; }
  .bassa { position: fixed; left: 0; right: 0; z-index: 40; transform: translateY(-100%); border-top: 1px solid var(--inchiostro); padding: 0 8px; }
  .bassa.senza-tastiera { padding-bottom: env(safe-area-inset-bottom); }
  .riga { display: flex; align-items: center; gap: 4px; min-width: 0; }
  .strumenti { display: flex; flex-wrap: wrap; align-items: center; gap: 2px; min-width: 0; }
  .scorre { flex: 1; flex-wrap: nowrap; overflow-x: auto; scrollbar-width: none; overscroll-behavior-x: contain; }
  .scorre::-webkit-scrollbar { display: none; }
  .strumenti select { flex: none; min-height: 40px; border: 0; font-size: var(--t-m); color: var(--inchiostro); }
  .strumenti button { flex: none; display: inline-flex; align-items: center; justify-content: center; min-width: 40px; height: 40px; padding: 0 6px; font-size: var(--t-l); }
  .bassa .strumenti button { min-width: 44px; height: 48px; }
  .strumenti button[aria-pressed='true'] { background: var(--inchiostro); color: var(--sfondo); }
  .strumenti :global(.icona) { display: inline-flex; align-items: center; justify-content: center; }
  .stacco { width: 1px; height: 22px; margin: 0 4px; background: var(--filetto); }
  .giu { flex: none; display: flex; align-items: center; justify-content: center; width: 52px; height: 48px; border-left: 1px solid var(--filetto); }
  .forte { font-weight: 700; }
  .corsivo { font-style: italic; font-family: var(--font-titoli); font-size: var(--t-xl); }
  .sottolineato { text-decoration: underline; text-underline-offset: 3px; }
  .barrato { text-decoration: line-through; }
  .tinta { text-decoration: underline; text-decoration-color: var(--accento); text-decoration-thickness: 3px; text-underline-offset: 4px; }
  .colori { display: flex; align-items: center; gap: 4px; padding-top: 4px; }
  .campione { width: 44px; height: 44px; display: flex; align-items: center; justify-content: center; }
  .campione span { width: 26px; height: 26px; border-radius: 50%; background: var(--tinta); border: 1px solid var(--filetto); }
  .link { display: flex; align-items: center; gap: 12px; padding-top: 4px; }
  .link input { flex: 1; min-width: 0; min-height: 40px; border: 0; border-bottom: 1px solid var(--inchiostro); border-radius: 0; background: transparent; font-size: var(--t-l); }
  .menu { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 0 12px; max-height: 38dvh; overflow-y: auto; padding-top: 4px; }
  .voce-menu { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 0 8px; text-align: left; font-size: var(--t-m); }
  .voce-menu.scelta { background: var(--inchiostro); color: var(--sfondo); }
  .simbolo { flex: none; display: flex; justify-content: center; width: 22px; font-family: var(--font-dati); font-size: var(--t-s); }
  .comparsa { position: absolute; z-index: 20; display: flex; flex-direction: column; width: 240px; max-height: 320px; overflow-y: auto; padding: 4px; background: var(--superficie); border: 1px solid var(--inchiostro); }
  .contesto { display: flex; gap: 6px; overflow-x: auto; scrollbar-width: none; padding: 6px 0 2px; }
  .contesto button { flex: none; min-height: 34px; padding: 0 10px; border: 1px solid var(--filetto); font-size: var(--t-s); }
  .contesto button[aria-pressed='true'] { border-color: var(--inchiostro); background: var(--inchiostro); color: var(--sfondo); }
  .aiuto { padding-top: 6px; font-size: var(--t-s); color: var(--attenuato); }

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
  .editor :global(.testo-nota.bianco > p:first-child) { position: relative; }
  .editor :global(.testo-nota.bianco > p:first-child::before) { content: var(--aiuto); position: absolute; color: var(--attenuato); pointer-events: none; }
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
  .editor :global(.testo-nota u) { text-underline-offset: 3px; }

  /* Cose da fare */
  .editor :global(.testo-nota li[data-fatto]) { list-style: none; position: relative; }
  .editor :global(.testo-nota li .spunta) { position: absolute; left: -1.4em; top: .3em; width: 1.05em; height: 1.05em; margin: 0; accent-color: var(--accento); }
  .editor :global(.testo-nota li[data-fatto='si'] > .voce > p) { text-decoration: line-through; color: var(--attenuato); }

  /* Tabelle: se sono larghe scorrono loro, non la pagina. */
  .editor :global(.testo-nota) { overflow-x: auto; }
  .editor :global(.testo-nota table) { width: 100%; border-collapse: collapse; font-size: var(--t-m); }
  .editor :global(.testo-nota :is(th, td)) { min-width: 64px; padding: 6px 8px; border: 1px solid var(--filetto); text-align: left; vertical-align: top; }
  .editor :global(.testo-nota th) { font-weight: 600; background: var(--superficie); border-bottom-color: var(--inchiostro); }
  .editor :global(.testo-nota .selectedCell) { outline: 2px solid var(--accento); outline-offset: -2px; }

  /* Riquadri */
  .editor :global(.testo-nota .richiamo) { --bordo: #4C6FD9; padding: 8px 12px 10px; border-left: 4px solid var(--bordo); background: color-mix(in srgb, var(--bordo) 12%, transparent); }
  .editor :global(.testo-nota .richiamo::before) { content: attr(data-nome); display: block; font-family: var(--font-dati); font-size: var(--t-xs); text-transform: uppercase; letter-spacing: .06em; color: var(--inchiostro-2); }
  .editor :global(.testo-nota .richiamo > * + *) { margin-top: .5em; }
  .editor :global(.testo-nota .richiamo-titolo) { font-weight: 600; min-height: 1.4em; }
  .editor :global(.testo-nota .richiamo[data-richiamo='tip']) { --bordo: #2E9E57; }
  .editor :global(.testo-nota .richiamo[data-richiamo='important']) { --bordo: #8A55C9; }
  .editor :global(.testo-nota .richiamo[data-richiamo='warning']) { --bordo: #E07B1A; }
  .editor :global(.testo-nota .richiamo[data-richiamo='question']) { --bordo: #C9A227; }
  .editor :global(.testo-nota .richiamo[data-richiamo='example']) { --bordo: #2A9DB0; }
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
