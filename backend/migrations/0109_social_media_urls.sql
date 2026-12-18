-- Atualiza os links das imagens publicadas no antigo fórum para a rota atual.
UPDATE forum_posts
SET body_markdown = replace(body_markdown, 'https://api.baudeberries.com/forum/media/', 'https://api.baudeberries.com/social/media/')
WHERE instr(body_markdown, 'https://api.baudeberries.com/forum/media/') > 0;

UPDATE forum_comments
SET body_markdown = replace(body_markdown, 'https://api.baudeberries.com/forum/media/', 'https://api.baudeberries.com/social/media/')
WHERE instr(body_markdown, 'https://api.baudeberries.com/forum/media/') > 0;
