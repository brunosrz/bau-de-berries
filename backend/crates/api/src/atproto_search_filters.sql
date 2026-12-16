 AND (
   ?2 <> 'searchPostsV2' OR (
     instr(lower(p.title || ' ' || p.body_markdown),lower(?12)) > 0
     AND
     (COALESCE(json_array_length(?11,'$.authors'),0)=0 OR EXISTS (
       SELECT 1 FROM json_each(?11,'$.authors') f
       WHERE lower(f.value) IN (lower(a.atproto_did),lower(a.handle),lower(a.handle || '.social.baudeberries.com'))
     ))
     AND NOT EXISTS (
       SELECT 1 FROM json_each(?11,'$.excludeAuthors') f
       WHERE lower(f.value) IN (lower(a.atproto_did),lower(a.handle),lower(a.handle || '.social.baudeberries.com'))
     )
     AND (json_extract(?11,'$.following[0]') IS NOT 'true' OR EXISTS (
       SELECT 1 FROM forum_follows f WHERE f.follower_account_id=?1 AND f.followed_account_id=a.id
     ))
     AND (json_extract(?11,'$.repliesOnly[0]') IS NOT 'true' OR json_type(r.value_json,'$.reply') IS NOT NULL)
     AND (json_extract(?11,'$.excludeReplies[0]') IS NOT 'true' OR json_type(r.value_json,'$.reply') IS NULL)
     AND (json_extract(?11,'$.hasMedia[0]') IS NOT 'true' OR json_type(r.value_json,'$.embed') IS NOT NULL)
     AND (json_extract(?11,'$.hasVideo[0]') IS NOT 'true' OR
       json_extract(r.value_json,'$.embed.$type')='app.bsky.embed.video' OR
       json_extract(r.value_json,'$.embed.media.$type')='app.bsky.embed.video')
     AND (json_extract(?11,'$.since[0]') IS NULL OR julianday(p.published_at)>=julianday(json_extract(?11,'$.since[0]')))
     AND (json_extract(?11,'$.until[0]') IS NULL OR julianday(p.published_at)<julianday(json_extract(?11,'$.until[0]')))
     AND (json_extract(?11,'$.threadRootUri[0]') IS NULL OR json_extract(r.value_json,'$.reply.root.uri')=json_extract(?11,'$.threadRootUri[0]'))
     AND (json_extract(?11,'$.replyParentUri[0]') IS NULL OR json_extract(r.value_json,'$.reply.parent.uri')=json_extract(?11,'$.replyParentUri[0]'))
     AND (COALESCE(json_array_length(?11,'$.languages'),0)=0 OR EXISTS (
       SELECT 1 FROM json_each(r.value_json,'$.langs') l JOIN json_each(?11,'$.languages') f ON lower(l.value)=lower(f.value)
     ))
     AND NOT EXISTS (
       SELECT 1 FROM json_each(r.value_json,'$.langs') l JOIN json_each(?11,'$.excludeLanguages') f ON lower(l.value)=lower(f.value)
     )
     AND (COALESCE(json_array_length(?11,'$.hashtags'),0)=0 OR EXISTS (
       SELECT 1 FROM json_tree(r.value_json,'$.facets') t JOIN json_each(?11,'$.hashtags') f ON lower(t.value)=lower(f.value) WHERE t.key='tag'
     ))
     AND NOT EXISTS (
       SELECT 1 FROM json_tree(r.value_json,'$.facets') t JOIN json_each(?11,'$.excludeHashtags') f ON lower(t.value)=lower(f.value) WHERE t.key='tag'
     )
     AND (COALESCE(json_array_length(?11,'$.mentions'),0)=0 OR EXISTS (
       SELECT 1 FROM json_tree(r.value_json,'$.facets') t JOIN json_each(?11,'$.mentions') f ON t.value=f.value WHERE t.key='did'
     ))
     AND NOT EXISTS (
       SELECT 1 FROM json_tree(r.value_json,'$.facets') t JOIN json_each(?11,'$.excludeMentions') f ON t.value=f.value WHERE t.key='did'
     )
     AND (COALESCE(json_array_length(?11,'$.urls'),0)=0 OR EXISTS (
       SELECT 1 FROM json_tree(r.value_json) t JOIN json_each(?11,'$.urls') f ON t.value=f.value WHERE t.key='uri'
     ))
     AND NOT EXISTS (
       SELECT 1 FROM json_tree(r.value_json) t JOIN json_each(?11,'$.excludeUrls') f ON t.value=f.value WHERE t.key='uri'
     )
     AND (COALESCE(json_array_length(?11,'$.embeddedAtUris'),0)=0 OR EXISTS (
       SELECT 1 FROM json_tree(r.value_json,'$.embed') t JOIN json_each(?11,'$.embeddedAtUris') f ON t.value=f.value WHERE t.key='uri'
     ))
     AND NOT EXISTS (
       SELECT 1 FROM json_tree(r.value_json,'$.embed') t JOIN json_each(?11,'$.excludeEmbeddedAtUris') f ON t.value=f.value WHERE t.key='uri'
     )
     AND (COALESCE(json_array_length(?11,'$.domains'),0)=0 OR EXISTS (
       SELECT 1 FROM json_tree(r.value_json) t JOIN json_each(?11,'$.domains') f
       WHERE t.key='uri' AND (lower(t.value)='https://' || lower(f.value) OR lower(t.value)='http://' || lower(f.value)
       OR instr(lower(t.value),'https://' || lower(f.value) || '/')=1 OR instr(lower(t.value),'http://' || lower(f.value) || '/')=1)
     ))
     AND NOT EXISTS (
       SELECT 1 FROM json_tree(r.value_json) t JOIN json_each(?11,'$.excludeDomains') f
       WHERE t.key='uri' AND (lower(t.value)='https://' || lower(f.value) OR lower(t.value)='http://' || lower(f.value)
       OR instr(lower(t.value),'https://' || lower(f.value) || '/')=1 OR instr(lower(t.value),'http://' || lower(f.value) || '/')=1)
     )
   )
 )
