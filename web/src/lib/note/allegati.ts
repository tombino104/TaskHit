// Gli allegati dentro il testo di una nota: «![nome](allegato:id)». Il nome dice di che cosa si tratta;
// i byte stanno sul dispositivo e sul server (vedi file.ts).

export const MASSIMO = 25 * 1024 * 1024;

export type Genere = 'immagine' | 'audio' | 'video' | 'pdf' | 'altro';
/** Solo questi tipi si mostrano o si riproducono: tutto il resto si scarica e basta. */
const TIPI: Record<string, [Genere, string]> = {
  jpg: ['immagine', 'image/jpeg'], jpeg: ['immagine', 'image/jpeg'], png: ['immagine', 'image/png'], gif: ['immagine', 'image/gif'],
  webp: ['immagine', 'image/webp'], avif: ['immagine', 'image/avif'], heic: ['immagine', 'image/heic'],
  mp3: ['audio', 'audio/mpeg'], m4a: ['audio', 'audio/mp4'], aac: ['audio', 'audio/aac'], wav: ['audio', 'audio/wav'], ogg: ['audio', 'audio/ogg'], opus: ['audio', 'audio/ogg'], flac: ['audio', 'audio/flac'],
  mp4: ['video', 'video/mp4'], m4v: ['video', 'video/mp4'], mov: ['video', 'video/quicktime'], webm: ['video', 'video/webm'],
  pdf: ['pdf', 'application/pdf'],
};
const tipo = (nome: string): [Genere, string] => TIPI[nome.slice(nome.lastIndexOf('.') + 1).toLowerCase()] ?? ['altro', 'application/octet-stream'];
export const genereDi = (nome: string): Genere => tipo(nome)[0];
export const mimeDi = (nome: string): string => tipo(nome)[1];

/** Un nome che può stare in un collegamento markdown e in un file, conservando l'estensione. */
export function nomeAllegato(nome: string): string {
  const pulito = nome.replace(/[\u0000-\u001f[\]()<>|\\/:*?"#^`]+/g, ' ').replace(/\s+/g, ' ').trim().replace(/^[.\s]+/, '');
  const punto = pulito.lastIndexOf('.');
  const estensione = punto > 0 && pulito.length - punto <= 10 ? pulito.slice(punto) : '';
  return (pulito.slice(0, pulito.length - estensione.length).slice(0, 90).trim() || 'file') + estensione;
}

const RIFERIMENTO = /\]\(allegato:([0-9a-f]{32})\)/g;
/** Gli allegati che un testo usa, ognuno una volta. */
export const riferimenti = (markdown: string): string[] => [...new Set(Array.from(markdown.matchAll(RIFERIMENTO), (m) => m[1]!))];
/** Come sopra, con il nome che ciascuno ha nel testo. */
export const allegatiDi = (markdown: string): { id: string; nome: string }[] =>
  riferimenti(markdown).map((id) => ({ id, nome: nomeAllegato(new RegExp(`!\\[([^\\]\\n]*)\\]\\(allegato:${id}\\)`).exec(markdown)?.[1] ?? 'file') }));
export const cambiaRiferimento = (markdown: string, da: string, a: string): string => markdown.replaceAll(`](allegato:${da})`, `](allegato:${a})`);

export const peso = (byte: number): string => (byte < 1_000_000 ? `${Math.max(1, Math.round(byte / 1000))} kB` : `${(byte / 1_000_000).toLocaleString(undefined, { maximumFractionDigits: 1 })} MB`);

/** Nomi diversi per file diversi nella stessa cartella: «foto.jpg», «foto 2.jpg». */
export function nomiUnici(nomi: string[]): string[] {
  const presi = new Set<string>();
  return nomi.map((nome) => {
    const punto = nome.lastIndexOf('.');
    const [base, est] = punto > 0 ? [nome.slice(0, punto), nome.slice(punto)] : [nome, ''];
    let scelto = nome;
    for (let i = 2; presi.has(scelto.toLowerCase()); i++) scelto = `${base} ${i}${est}`;
    presi.add(scelto.toLowerCase());
    return scelto;
  });
}
