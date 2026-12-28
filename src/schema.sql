CREATE TABLE IF NOT EXISTS config (
  chave TEXT PRIMARY KEY,
  valor TEXT
);

-- Cache do calendário de animes (temporada + lançamentos futuros, AniList).
-- Dados públicos de catálogo; não guarda nada pessoal. Trocado a cada atualização.
CREATE TABLE IF NOT EXISTS anime_cache (
  chave         TEXT PRIMARY KEY,   -- 'calendario' | 'lancamentos'
  dados         TEXT NOT NULL,      -- JSON
  atualizado_em TEXT NOT NULL
);

-- Progresso pessoal dos animes que o usuario acompanha (aba "Animes da semana").
-- Guarda so o que e do usuario (episodio visto, seguindo); o resto vem da AniList ao vivo.
CREATE TABLE IF NOT EXISTS anime_tracking (
  anilist_id    INTEGER PRIMARY KEY,
  titulo        TEXT,               -- so pra referencia legivel
  ep_visto      INTEGER NOT NULL DEFAULT 0,
  seguindo      INTEGER NOT NULL DEFAULT 0,  -- 1 = na minha lista
  favorito      INTEGER NOT NULL DEFAULT 0,  -- 1 = anime favorito (aba "favoritos da semana")
  site_url      TEXT,               -- link direto pra assistir ESTE anime (memorizado)
  atualizado_em TEXT
);

-- Cache de sinopses traduzidas pra PT-BR (traduz 1x por anime; so texto publico).
CREATE TABLE IF NOT EXISTS anime_sinopse (
  anilist_id    INTEGER PRIMARY KEY,
  pt            TEXT,
  atualizado_em TEXT
);
