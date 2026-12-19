import {useEffect, useState} from 'react'

import * as messages from '#/paraglide/messages.js'
import {useLanguagePrefs} from '#/state/preferences'

const storageKey = 'desenvolvedores-privacy-preferences-v1'
const measurement = process.env.EXPO_PUBLIC_GA_MEASUREMENT_ID
const measurementId = /^G-[A-Z0-9]+$/.test(measurement ?? '') ? measurement : undefined

type AnalyticsWindow = Window & {
  dataLayer?: IArguments[]
  gtag?: (...args: unknown[]) => void
}

function readConsent(): boolean {
  try {
    const value = JSON.parse(localStorage.getItem(storageKey) || 'null')
    return value?.version === 1 && value.analytics === true
  } catch {
    return false
  }
}

export function PrivacyAnalytics() {
  const {appLanguage} = useLanguagePrefs()
  const locale = appLanguage.startsWith('pt') ? 'pt' : appLanguage.startsWith('es') ? 'es' : 'en'
  const [allowed, setAllowed] = useState(false)
  const [open, setOpen] = useState(false)

  useEffect(() => {
    setAllowed(readConsent())
    const sync = (event: StorageEvent) => {
      if (event.key === storageKey) setAllowed(readConsent())
    }
    window.addEventListener('storage', sync)
    return () => window.removeEventListener('storage', sync)
  }, [])

  useEffect(() => {
    if (!measurementId) return
    const target = window as AnalyticsWindow
    if (!allowed) {
      target.gtag?.('consent', 'update', {analytics_storage: 'denied'})
      return
    }
    if (!target.gtag) {
      const layer = (target.dataLayer = target.dataLayer || [])
      target.gtag = function () { layer.push(arguments) }
      target.gtag('consent', 'default', {
        analytics_storage: 'granted', ad_storage: 'denied',
        ad_user_data: 'denied', ad_personalization: 'denied',
      })
      target.gtag('js', new Date())
      target.gtag('config', measurementId, {send_page_view: false})
      const script = document.createElement('script')
      script.async = true
      script.src = 'https://www.googletagmanager.com/gtag/js?id=' + measurementId
      document.head.appendChild(script)
    } else {
      target.gtag('consent', 'update', {analytics_storage: 'granted'})
    }
    let previous = ''
    const track = () => {
      const path = location.pathname
      if (path === previous) return
      previous = path
      target.gtag?.('event', 'page_view', {page_path: path, page_location: location.origin + path})
    }
    track()
    window.addEventListener('popstate', track)
    // O navegador usa History API para navegar entre telas sem recarregar a página.
    const timer = window.setInterval(track, 1000)
    return () => { window.removeEventListener('popstate', track); window.clearInterval(timer) }
  }, [allowed])

  const save = (analytics: boolean) => {
    try {
      localStorage.setItem(storageKey, JSON.stringify({version: 1, analytics, updatedAt: new Date().toISOString()}))
    } catch { return }
    setAllowed(analytics)
    setOpen(false)
  }
  const button = {border: '1px solid #54545f', borderRadius: 20, padding: '8px 14px', background: '#22222b', color: '#fff', cursor: 'pointer'} as const
  return <>
    <button type="button" onClick={() => setOpen(true)} style={{...button, position: 'fixed', bottom: 12, right: 12, zIndex: 10, fontSize: 12}}>
      {messages.analytics_settings({}, {locale})}
    </button>
    {open && <div role="presentation" onClick={() => setOpen(false)} style={{position: 'fixed', inset: 0, background: '#0009', display: 'grid', placeItems: 'center', zIndex: 10000}}>
      <section role="dialog" aria-modal="true" aria-label={messages.privacy_center_title({}, {locale})} onClick={event => event.stopPropagation()}
        style={{background: '#202028', color: '#fff', padding: 24, borderRadius: 16, maxWidth: 420, margin: 16}}>
        <h2>{messages.privacy_center_title({}, {locale})}</h2>
        <p>{messages.privacy_center_copy({}, {locale})}</p>
        <div style={{display: 'flex', flexWrap: 'wrap', gap: 8}}>
          <button style={button} onClick={() => save(true)}>{messages.privacy_accept({}, {locale})}</button>
          <button style={button} onClick={() => save(false)}>{messages.privacy_reject({}, {locale})}</button>
          <button style={button} onClick={() => setOpen(false)}>{messages.privacy_close({}, {locale})}</button>
        </div>
      </section>
    </div>}
  </>
}
