<!-- Sul computer, accanto alla nota aperta: cartelle e sottocartelle con dentro le note, come un blocco appunti. -->
<script lang="ts" module>
  import { SvelteMap } from 'svelte/reactivity';
  /** Le cartelle aperte o chiuse a mano: restano così passando da una nota all'altra. */
  const scelte = new SvelteMap<string, boolean>();
</script>

<script lang="ts">
  import { t } from '../i18n';
  import Icona from './Icona.svelte';
  import { app } from '../store.svelte';
  import { scambia } from '../router.svelte';
  import { note } from '../note/note.svelte';
  import { alberoPersonale, daApprovare, nelLuogo, ordina, voceClasse, type Voce } from '../note/cartelle';

  let { corrente }: { corrente: string } = $props();

  const io = $derived(app.utente?.id ?? '');
  const materie = $derived(app.meta?.tags.filter((m) => !m.mia) ?? []);
  const voci = $derived<Voce[]>(ordina([
    ...note.classe.map((x) => voceClasse(x, io)),
    ...note.personali.map((x): Voce => ({ genere: 'personale', chiave: `p.${x.id}`, nota: x, titolo: x.title, corpo: x.body, materia: x.tag_id, quando: x.updated_at, attesa: x.attesa, errore: x.errore })),
  ], 'titolo'));
  const personali = $derived(alberoPersonale(note.personali));
  const approvare = $derived(voci.filter((v) => nelLuogo(v, { tipo: 'approvare' }, io)));

  const cartella = (id: string) => voci.filter((v) => nelLuogo(v, { tipo: 'cartella', id }, io));
  const materia = (id: string | null) => voci.filter((v) => nelLuogo(v, { tipo: 'materia', id }, io));
  const private_ = (percorso: string) => voci.filter((v) => v.genere === 'personale' && v.nota.folder === percorso);
  const figlie = (padre: string | null, tag: string | null) => note.cartelle.filter((c) => c.tag_id === tag && c.parent_id === padre);

  /** Si apre da sola la strada fino alla nota che si sta guardando. */
  const dentro = (elenco: Voce[]) => elenco.some((v) => v.chiave === corrente);
  const conCartella = (id: string): boolean => dentro(cartella(id)) || note.cartelle.some((c) => c.parent_id === id && conCartella(c.id));
  const conMateria = (tag: string | null) => dentro(materia(tag)) || figlie(null, tag).some((c) => conCartella(c.id));
  const conPercorso = (p: string) => voci.some((v) => v.chiave === corrente && v.genere === 'personale' && (v.nota.folder === p || v.nota.folder.startsWith(`${p}/`)));
  const conPrivate = () => voci.some((v) => v.chiave === corrente && v.genere === 'personale');

  const apri = (e: MouseEvent, chiave: string) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey) return;
    e.preventDefault();
    if (chiave !== corrente) scambia(`nota/${chiave}`);
  };
  const piena = (tag: string | null) => materia(tag).length > 0 || figlie(null, tag).length > 0;
</script>

{#snippet pagine(elenco: Voce[])}
  {#each elenco as v (v.chiave)}
    <a class="pagina" href="#/nota/{v.chiave}" aria-current={v.chiave === corrente ? 'page' : undefined} onclick={(e) => apri(e, v.chiave)}>
      <span>{v.titolo || t('Senza titolo')}</span>
      {#if v.genere === 'classe' && daApprovare(v.nota, io)}<i class="pallino" title={t('Da approvare')}></i>{/if}
    </a>
  {/each}
{/snippet}

{#snippet ramo(chiave: string, nome: string, daSola: boolean, tinta: string | undefined, contenuto: import('svelte').Snippet)}
  <details open={scelte.get(chiave) ?? daSola} ontoggle={(e) => { if (e.currentTarget.open !== (scelte.get(chiave) ?? daSola)) scelte.set(chiave, e.currentTarget.open); }}>
    <summary>
      <span class="freccia"><Icona nome="destra" size={14} /></span>
      {#if tinta}<i class="quadratino" style:background={tinta}></i>{/if}
      <span class="etichetta">{nome}</span>
    </summary>
    <div class="dentro">{@render contenuto()}</div>
  </details>
{/snippet}

{#snippet diClasse(id: string, nome: string)}
  {#snippet corpo()}
    {#each note.cartelle.filter((c) => c.parent_id === id) as c (c.id)}{@render diClasse(c.id, c.name)}{/each}
    {@render pagine(cartella(id))}
  {/snippet}
  {@render ramo(`c.${id}`, nome, conCartella(id), undefined, corpo)}
{/snippet}

{#snippet dellaMateria(tag: string | null, nome: string, tinta: string | undefined)}
  {#snippet corpo()}
    {#each figlie(null, tag) as c (c.id)}{@render diClasse(c.id, c.name)}{/each}
    {@render pagine(materia(tag))}
  {/snippet}
  {@render ramo(`m.${tag ?? ''}`, nome, conMateria(tag), tinta, corpo)}
{/snippet}

{#snippet mia(percorso: string, nome: string, livello: number)}
  {#snippet corpo()}
    {#each personali.filter((r) => r.livello === livello + 1 && r.percorso.startsWith(`${percorso}/`)) as r (r.percorso)}{@render mia(r.percorso, r.nome, r.livello)}{/each}
    {@render pagine(private_(percorso))}
  {/snippet}
  {@render ramo(`p.${percorso}`, nome, conPercorso(percorso), undefined, corpo)}
{/snippet}

<nav class="esplora" aria-label={t('Cartelle')}>
  <a class="nuova" href="#/nota/nuova"><Icona nome="piu" size={16} />{t('Nuova nota')}</a>
  {#if approvare.length}
    {#snippet attesa()}{@render pagine(approvare)}{/snippet}
    {@render ramo('approvare', t('Da approvare'), true, undefined, attesa)}
  {/if}
  {#if note.personali.length}
    {#snippet sole()}
      {#each personali.filter((r) => r.livello === 0) as r (r.percorso)}{@render mia(r.percorso, r.nome, 0)}{/each}
      {@render pagine(private_(''))}
    {/snippet}
    {@render ramo('private', t('Solo private'), conPrivate(), undefined, sole)}
  {/if}
  {#each materie.filter((x) => piena(x.id)) as x (x.id)}{@render dellaMateria(x.id, x.name, x.color)}{/each}
  {#if piena(null)}{@render dellaMateria(null, t('Senza materia'), undefined)}{/if}
</nav>

<style>
  .esplora { display: flex; flex-direction: column; min-width: 0; font-size: var(--t-m); }
  .nuova { display: flex; align-items: center; gap: 8px; min-height: 40px; border-bottom: 1px solid var(--inchiostro); font-weight: 600; }
  summary { display: flex; align-items: center; gap: 8px; min-height: 36px; cursor: pointer; list-style: none; border-bottom: 1px solid var(--filetto); }
  summary::-webkit-details-marker { display: none; }
  .freccia { display: flex; color: var(--attenuato); }
  details[open] > summary .freccia { transform: rotate(90deg); }
  .etichetta { min-width: 0; overflow-wrap: anywhere; }
  .dentro { display: flex; flex-direction: column; margin-left: 6px; padding-left: 14px; border-left: 1px solid var(--filetto); }
  .pagina { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 34px; padding: 4px 6px; color: var(--inchiostro-2); line-height: 1.25; }
  .pagina span { min-width: 0; overflow-wrap: anywhere; }
  .pagina[aria-current='page'] { background: var(--inchiostro); color: var(--sfondo); }
  .pallino { flex: none; width: 8px; height: 8px; border-radius: 50%; background: var(--accento); }
</style>
