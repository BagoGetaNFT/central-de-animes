import { temLogins } from './leitor.js';

export const APP = { nome: 'Central de Animes', sub: 'seus animes', icone: '📺' };

export const MENU = [
  { rota: '/', label: 'Dashboard', icone: '🏠' },
  { sep: 'Anime' },
  { rota: '/pesquisa-anime', label: 'Pesquisa anime', icone: '🔎' },
  { rota: '/favoritos-anime', label: 'Favoritos', icone: '⭐' },
  { rota: '/temporada', label: 'Animes da semana', icone: '📺' },
  { rota: '/calendario', label: 'Calendário', icone: '📅' },
  { rota: '/lancamentos', label: 'Lançamentos', icone: '🆕' },
  { rota: '/anime', label: 'Adaptações p/ anime', icone: '🎬' },
  ...(temLogins() ? [{ rota: '/login', label: 'Login', icone: '🔑' }] : []),
  { sep: 'Sistema' },
  { rota: '/config', label: 'Configurações', icone: '⚙️' },
];
