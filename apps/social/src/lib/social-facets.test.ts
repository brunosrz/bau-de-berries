import {socialFacets} from './social-views'

describe('facetas de publicações do Baú', () => {
  it('reconhece links e hashtags com índices UTF-8', () => {
    const facets = socialFacets('Olá 🌟 #jogos https://example.com')
    expect(facets?.flatMap(f => f.features.map(feature => feature.$type))).toEqual(
      expect.arrayContaining(['app.bsky.richtext.facet#tag', 'app.bsky.richtext.facet#link']),
    )
    expect(facets?.[0].index.byteStart).toBeGreaterThan(0)
  })

  it('não cria menções com identificadores não resolvidos', () => {
    expect(socialFacets('@alice.example.com')).toEqual([])
  })
})
