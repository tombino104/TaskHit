import { describe, expect, it } from 'vitest';
import { passwordDebole } from './password-debole';

describe('password troppo facili', () => {
  it('rifiuta le più comuni, anche con numeri e sostituzioni', () => {
    for (const p of ['password123', 'P@ssw0rd2024!', 'qwertyuiop', 'aaaaaaaaaaaa', '1234567890', 'Lorenzo2024']) expect(passwordDebole(p), p).not.toBeNull();
  });
  it('rifiuta il proprio nome', () => expect(passwordDebole('Mario Rossi 99', 'mario rossi')).not.toBeNull());
  it('accetta una frase lunga', () => expect(passwordDebole('il gatto beve il caffè alle sette')).toBeNull());
});
