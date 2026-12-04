// Un archivio zip senza compressione: serve a scaricare una nota insieme ai suoi allegati, che sono
// quasi sempre già compressi.

const TAVOLA = Array.from({ length: 256 }, (_, i) => {
  let c = i;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
export function crc32(dati: Uint8Array): number {
  let c = 0xffffffff;
  for (const b of dati) c = TAVOLA[(c ^ b) & 0xff]! ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

/** Numeri in ordine «little endian», di due o quattro byte. */
function campi(...voci: [number, 2 | 4][]): Uint8Array {
  const out = new Uint8Array(voci.reduce((s, [, n]) => s + n, 0));
  const vista = new DataView(out.buffer);
  let qui = 0;
  for (const [valore, n] of voci) { if (n === 2) vista.setUint16(qui, valore, true); else vista.setUint32(qui, valore, true); qui += n; }
  return out;
}

export function zip(file: { nome: string; dati: Uint8Array }[], quando = new Date()): Uint8Array[] {
  const ora = (quando.getHours() << 11) | (quando.getMinutes() << 5) | (quando.getSeconds() >> 1);
  const giorno = ((quando.getFullYear() - 1980) << 9) | ((quando.getMonth() + 1) << 5) | quando.getDate();
  const pezzi: Uint8Array[] = [];
  const indice: Uint8Array[] = [];
  let posto = 0;
  for (const f of file) {
    const nome = new TextEncoder().encode(f.nome);
    // 0x0800: il nome è scritto in UTF-8.
    const comuni: [number, 2 | 4][] = [[20, 2], [0x0800, 2], [0, 2], [ora, 2], [giorno, 2], [crc32(f.dati), 4], [f.dati.length, 4], [f.dati.length, 4], [nome.length, 2], [0, 2]];
    const testa = campi([0x04034b50, 4], ...comuni);
    pezzi.push(testa, nome, f.dati);
    indice.push(campi([0x02014b50, 4], [20, 2], ...comuni, [0, 2], [0, 2], [0, 2], [0, 4], [posto, 4]), nome);
    posto += testa.length + nome.length + f.dati.length;
  }
  const lungo = indice.reduce((s, p) => s + p.length, 0);
  return [...pezzi, ...indice, campi([0x06054b50, 4], [0, 2], [0, 2], [file.length, 2], [file.length, 2], [lungo, 4], [posto, 4], [0, 2])];
}
