import {
  isExternalUrl,
  isSocialUrl,
  isTrustedUrl,
  toShareUrl,
  toSocialUrl,
} from './url-helpers'

describe('links do Social', () => {
  it('preserva caminho, consulta e fragmento ao compartilhar', () => {
    const path = '/search?q=criacao#resultados'
    expect(toShareUrl(path)).toBe(
      'https://social.baudeberries.com/search?q=criacao#resultados',
    )
    expect(toSocialUrl('/profile/alice/post/123')).toBe(
      'https://social.baudeberries.com/profile/alice/post/123',
    )
  })

  it('reconhece apenas a origem exata do Social', () => {
    expect(isSocialUrl('https://social.baudeberries.com/profile/alice')).toBe(true)
    expect(isSocialUrl('https://social.baudeberries.com.evil.example/')).toBe(false)
    expect(isSocialUrl('https://bsky.app/profile/alice')).toBe(false)
    expect(isExternalUrl('https://example.com/')).toBe(true)
    expect(isTrustedUrl('/profile/alice')).toBe(true)
    expect(isTrustedUrl('//evil.example/')).toBe(false)
    expect(isTrustedUrl('https://social.baudeberries.com.evil.example/')).toBe(false)
    expect(isTrustedUrl('https://social.baudeberries.com@evil.example/')).toBe(false)
    expect(toShareUrl('https://example.com/a?q=1')).toBe('https://example.com/a?q=1')
  })
})
