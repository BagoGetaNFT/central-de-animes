// Gera "pronto/Central de Animes.exe". Uso: node gerar.mjs
import { execSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const RAIZ = import.meta.dirname;
const rodar = (comando, pasta = RAIZ, env = {}) => execSync(comando, { cwd: pasta, stdio: 'inherit', env: { ...process.env, ...env } });

const web = path.join(RAIZ, 'web');
if (!fs.existsSync(path.join(web, 'node_modules'))) rodar('npm ci', web);
rodar('npm run build', web); // escreve em "telas", que vai dentro do .exe

// Tira o caminho desta máquina (com o nome do usuário) de dentro do .exe.
const CARGO_ENCODED_RUSTFLAGS = [os.homedir(), RAIZ].map((p) => `--remap-path-prefix=${p}=.`).join('\x1f');
rodar('cargo build --release --locked', RAIZ, { CARGO_ENCODED_RUSTFLAGS });

const pronto = path.join(RAIZ, 'pronto');
fs.mkdirSync(pronto, { recursive: true });
const exe = path.join(pronto, 'Central de Animes.exe');
fs.copyFileSync(path.join(RAIZ, 'target', 'release', 'central-de-animes.exe'), exe);
console.log('\nPronto:', exe);
