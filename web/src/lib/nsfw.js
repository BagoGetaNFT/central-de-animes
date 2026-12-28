// Preferência de desfoque de capas +18 (ligado por padrão), compartilhada e reativa.
import { useSyncExternalStore } from 'react';

let _on;
try { _on = localStorage.getItem('blur_nsfw') !== '0'; } catch { _on = true; }
const subs = new Set();

export function nsfwOn() { return _on; }
export function setNsfw(v) {
  _on = !!v;
  try { localStorage.setItem('blur_nsfw', _on ? '1' : '0'); } catch {}
  subs.forEach((f) => f());
}
export function useNsfw() {
  return useSyncExternalStore(
    (cb) => { subs.add(cb); return () => subs.delete(cb); },
    () => _on,
    () => _on,
  );
}
