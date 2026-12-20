import {type useAppviewClient} from '#/state/session'
import {app} from '#/lexicons'

type Client = ReturnType<typeof useAppviewClient>

/** A descoberta do Baú usa registros públicos, sem um serviço externo de recomendações. */
export async function getSocialDiscovery(
  client: Client,
  languages: string[],
  signal: AbortSignal,
  publicationsOnly = false,
) {
  const data = await client.call(
    app.bsky.unspecced.getAtmosphereExploreTab,
    languages.length ? {langs: languages} : {},
    {signal},
  )
  const views = publicationsOnly
    ? data.publications.items.map(item => ({
        ...item.view,
        $type: item.view.$type ?? ('app.bsky.embed.external#viewArticlePublication' as const),
      }))
    : [
        ...data.articles.items.map(item => ({
          ...item.view,
          $type: item.view.$type ?? ('app.bsky.embed.external#viewArticle' as const),
        })),
        ...data.photos.items.map(item => ({
          ...item.view,
          $type: item.view.$type ?? ('app.bsky.embed.external#viewGallery' as const),
        })),
      ]
  return {
    items: views.map(view => ({view, feedContext: undefined as string | undefined})),
    // A descoberta local não usa identificadores de feedback de um gerador externo.
    recIdStr: '',
    feedUri: '',
    feedDid: '',
  }
}

export type SocialDiscovery = Awaited<ReturnType<typeof getSocialDiscovery>>
