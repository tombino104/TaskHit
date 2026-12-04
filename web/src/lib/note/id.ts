import { randomBytes } from '../crypto';

/** Un identificativo scelto dal dispositivo: così ciò che si crea senza rete si può rimandare senza doppioni. */
export const nuovoId = (): string => Array.from(randomBytes(16), (b) => b.toString(16).padStart(2, '0')).join('');
