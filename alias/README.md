# Kobiety kontra faceci

Imprezowa gra w tłumaczenie słów na jeden telefon. Kobiety tłumaczą męskie słowa, faceci kobiece.
Statyczna strona na Cloudflare Workers, bez backendu i bez builda.

```bash
cd alias
npx wrangler dev      # lokalnie
npx wrangler deploy   # publikacja na *.workers.dev
```

Karty są w `public/slowa.js`: dwie listy słów oddzielonych przecinkami.
