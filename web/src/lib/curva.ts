/**
 * La linea del grafico: una curva che passa per la cima di ogni colonna. Fra due punti le tangenti sono
 * orizzontali, così non scende mai sotto lo zero né supera i blocchi. In orizzontale una colonna vale 1.
 */
export function curva(totali: number[], unita: number, altezza: number): string {
  const y = (n: number) => +(altezza - n * unita).toFixed(2);
  return totali.map((n, i) => (i === 0 ? `M0.5 ${y(n)}` : `C${i} ${y(totali[i - 1]!)} ${i} ${y(n)} ${i + 0.5} ${y(n)}`)).join(' ');
}
