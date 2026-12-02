// Il server non vede mai la password: i controlli sulla scelta si fanno qui, sul dispositivo.
import { t } from './i18n';

const COMUNI = [
  'password', 'passw0rd', 'qwerty', 'qwertyuiop', 'qwertyuiopasdfghjkl', 'azerty', 'asdfghjkl', 'zxcvbnm', 'abcdefgh', 'abcdefghij', 'abcdefghijkl',
  'letmein', 'welcome', 'iloveyou', 'admin', 'administrator', 'administrator1', 'changeme', 'default', 'master', 'monkey', 'dragon', 'football', 'baseball',
  'trustno1', 'sunshine', 'princess', 'superman', 'batman', 'starwars', 'pokemon', 'minecraft', 'fortnite', 'roblox', 'brawlstars', 'ciaociao', 'ciaobello',
  'password1', 'password123', 'taskhit', 'scuola', 'scuolascuola', 'studente', 'classe', 'calendario', 'compiti', 'juventus', 'milan', 'inter', 'napoli', 'roma',
  'forzajuve', 'forzaroma', 'forzanapoli', 'forzamilan', 'forzainter', 'ilovemyself', 'mamma', 'mammamia', 'amoreamore', 'tiamo', 'tiamotanto', 'italia',
  'italiano', 'giuseppe', 'francesco', 'alessandro', 'lorenzo', 'matteo', 'andrea', 'gabriele', 'riccardo', 'leonardo', 'sofia', 'giulia', 'aurora', 'martina',
];

/** Toglie cifre e simboli ai bordi e le sostituzioni più comuni: «P@ssw0rd2024!» diventa «password». */
function ridotta(p: string): string {
  const sost: Record<string, string> = { '0': 'o', '1': 'i', '3': 'e', '4': 'a', '5': 's', '7': 't', '@': 'a', '$': 's', '!': 'i' };
  const base = p.toLowerCase().replace(/^[^a-z0-9@$!]+|[^a-z0-9@$!]+$/g, '').replace(/[0-9!?.#*_-]+$/, '');
  return [...base].map((c) => sost[c] ?? c).join('').replace(/[^a-z]/g, '');
}

/** Un messaggio se la password è troppo prevedibile (o vicina al nome di chi la sceglie), altrimenti null. */
export function passwordDebole(password: string, ...nomi: (string | null | undefined)[]): string | null {
  const r = ridotta(password);
  const sola = /^(.)\1*$/.test(password) || /^(0123456789|1234567890|9876543210)/.test(password.replace(/\D/g, '')) && /^\d+$/.test(password);
  const nome = nomi.some((n) => { const x = ridotta(n ?? ''); return x.length >= 3 && r === x; });
  if (sola || nome || COMUNI.includes(r) || new Set(password).size < 4) return t('Questa password è troppo facile da indovinare: scegline un’altra.');
  return null;
}
