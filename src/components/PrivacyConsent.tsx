import { useEffect, useRef, useState } from 'react';
import { useRouterState } from '@tanstack/react-router';
import { m } from '../paraglide/messages.js';

type Preferences = {
  version: 1;
  analytics: boolean;
  updatedAt: string;
};

declare global {
  interface Window {
    dataLayer?: IArguments[];
    gtag?: (...args: unknown[]) => void;
    __privacyGpc?: boolean;
  }
  interface Navigator {
    globalPrivacyControl?: boolean;
  }
}

const PREFERENCES_KEY = 'desenvolvedores-privacy-preferences-v1';
const OPEN_SETTINGS_EVENT = 'desenvolvedores:open-privacy-settings';
const configuredMeasurementId = import.meta.env.VITE_GA_MEASUREMENT_ID;
const measurementId = /^G-[A-Z0-9]+$/.test(configuredMeasurementId ?? '')
  ? configuredMeasurementId
  : undefined;

function hasGpcSignal() {
  return (
    typeof navigator !== 'undefined' && navigator.globalPrivacyControl === true
  );
}

function loadPreferences(): Preferences | null {
  try {
    const stored = window.localStorage.getItem(PREFERENCES_KEY);
    if (!stored) return null;
    const parsed = JSON.parse(stored) as Partial<Preferences>;
    if (parsed.version !== 1 || typeof parsed.analytics !== 'boolean')
      return null;
    return {
      version: 1,
      analytics: parsed.analytics,
      updatedAt: typeof parsed.updatedAt === 'string' ? parsed.updatedAt : '',
    };
  } catch {
    return null;
  }
}

export function openPrivacySettings() {
  window.dispatchEvent(new Event(OPEN_SETTINGS_EVENT));
}

export function PrivacyConsent() {
  const pathname = useRouterState({
    select: (state) => state.location.pathname,
  });
  const [preferences, setPreferences] = useState<Preferences | null>(null);
  const [initialized, setInitialized] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [footerOffset, setFooterOffset] = useState(0);
  const [analyticsDraft, setAnalyticsDraft] = useState(false);
  const analyticsInitialized = useRef(false);
  const pageViewPath = useRef<string | null>(null);
  const gpcActive = hasGpcSignal();

  useEffect(() => {
    const current = loadPreferences();
    const gpc = hasGpcSignal();
    if (gpc && current?.analytics) {
      const updated = {
        version: 1 as const,
        analytics: false,
        updatedAt: new Date().toISOString(),
      };
      try {
        window.localStorage.setItem(PREFERENCES_KEY, JSON.stringify(updated));
      } catch {
        /* The current visit still honors GPC. */
      }
      setPreferences(updated);
    } else {
      setPreferences(current);
    }
    setInitialized(true);
  }, []);

  useEffect(() => {
    const handleOpen = () => {
      setAnalyticsDraft(preferences?.analytics === true && !hasGpcSignal());
      setSettingsOpen(true);
    };
    window.addEventListener(OPEN_SETTINGS_EVENT, handleOpen);
    return () => window.removeEventListener(OPEN_SETTINGS_EVENT, handleOpen);
  }, [preferences]);

  useEffect(() => {
    const footer = document.querySelector('footer');
    if (!footer) {
      setFooterOffset(0);
      return;
    }

    let frame = 0;
    const updateOffset = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        const footerTop = footer.getBoundingClientRect().top;
        const distanceIntoViewport = window.innerHeight - footerTop;
        setFooterOffset(Math.max(0, distanceIntoViewport + 12));
      });
    };

    updateOffset();
    window.addEventListener('scroll', updateOffset, { passive: true });
    window.addEventListener('resize', updateOffset);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener('scroll', updateOffset);
      window.removeEventListener('resize', updateOffset);
    };
  }, [pathname]);

  useEffect(() => {
    if (!initialized || !measurementId || !preferences?.analytics || gpcActive)
      return;

    const dataLayer = (window.dataLayer = window.dataLayer ?? []);
    window.gtag = function () {
      dataLayer.push(arguments);
    };
    window.gtag('consent', 'default', {
      analytics_storage: 'granted',
      ad_storage: 'denied',
      ad_user_data: 'denied',
      ad_personalization: 'denied',
    });
    window.gtag('js', new Date());
    window.gtag('config', measurementId, { send_page_view: false });

    if (!analyticsInitialized.current) {
      const script = document.createElement('script');
      script.async = true;
      script.src = `https://www.googletagmanager.com/gtag/js?id=${measurementId}`;
      script.dataset.analytics = 'google-analytics';
      document.head.appendChild(script);
      analyticsInitialized.current = true;
    }
  }, [gpcActive, initialized, preferences]);

  useEffect(() => {
    if (
      !preferences?.analytics ||
      !analyticsInitialized.current ||
      gpcActive ||
      pageViewPath.current === pathname
    )
      return;
    window.gtag?.('event', 'page_view', {
      page_path: pathname,
      page_location: `${window.location.origin}${pathname}`,
      page_title: document.title,
    });
    pageViewPath.current = pathname;
  }, [gpcActive, pathname, preferences]);

  function savePreferences(analytics: boolean) {
    const value: Preferences = {
      version: 1,
      analytics: Boolean(analytics && !hasGpcSignal()),
      updatedAt: new Date().toISOString(),
    };
    try {
      window.localStorage.setItem(PREFERENCES_KEY, JSON.stringify(value));
    } catch {
      /* Apply the choice for this visit if storage is blocked. */
    }
    if (analyticsInitialized.current) {
      window.gtag?.('consent', 'update', {
        analytics_storage: value.analytics ? 'granted' : 'denied',
      });
    }
    setPreferences(value);
    setAnalyticsDraft(value.analytics);
    setSettingsOpen(false);
  }

  const showBanner =
    initialized && Boolean(measurementId) && preferences === null;
  const showPanel = showBanner || settingsOpen;

  return (
    <>
      {showPanel ? (
        <aside
          aria-labelledby="privacy-consent-title"
          aria-modal="true"
          role="dialog"
          className="fixed inset-x-4 bottom-4 z-50 mx-auto max-h-[85svh] max-w-xl overflow-y-auto rounded-2xl border border-white/15 bg-zinc-950/95 p-5 text-white shadow-2xl shadow-black/40 backdrop-blur-xl sm:inset-x-6 sm:p-6"
        >
          <div className="flex items-start justify-between gap-4">
            <div>
              <p className="font-mono text-[9px] tracking-[.22em] text-sky-300 uppercase">
                {m.privacy_center_kicker()}
              </p>
              <h2
                id="privacy-consent-title"
                className="font-display mt-2 text-lg font-semibold"
              >
                {m.privacy_center_title()}
              </h2>
            </div>
            {settingsOpen ? (
              <button
                type="button"
                onClick={() => setSettingsOpen(false)}
                aria-label={m.privacy_close()}
                className="rounded-full border border-white/15 px-3 py-1 text-sm text-white/70 hover:text-white"
              >
                ×
              </button>
            ) : null}
          </div>
          <p className="mt-2 text-sm leading-6 text-white/65">
            {m.privacy_center_copy()}
          </p>
          <a
            href={
              pathname.startsWith('/en')
                ? '/en/privacy#cookies'
                : '/privacy#cookies'
            }
            className="mt-2 inline-block text-xs text-sky-300 underline underline-offset-4"
          >
            {m.privacy_read_policy()}
          </a>
          {settingsOpen ? (
            <div className="mt-5 space-y-3">
              <div className="flex items-start justify-between gap-4 rounded-xl border border-white/10 bg-white/[.03] p-4">
                <div>
                  <h3 className="text-sm font-semibold text-white">
                    {m.privacy_necessary_title()}
                  </h3>
                  <p className="mt-1 text-xs leading-5 text-white/55">
                    {m.privacy_necessary_copy()}
                  </p>
                </div>
                <span className="shrink-0 rounded-full border border-white/10 px-2 py-1 font-mono text-[9px] tracking-wide text-white/50 uppercase">
                  {m.privacy_always_on()}
                </span>
              </div>
              <label className="flex cursor-pointer items-start justify-between gap-4 rounded-xl border border-white/10 bg-white/[.03] p-4">
                <span>
                  <span className="block text-sm font-semibold text-white">
                    {m.privacy_analytics_title()}
                  </span>
                  <span className="mt-1 block text-xs leading-5 text-white/55">
                    {measurementId
                      ? m.privacy_analytics_copy()
                      : m.privacy_analytics_unconfigured()}
                    {gpcActive ? ` ${m.privacy_gpc_notice()}` : ''}
                  </span>
                </span>
                <input
                  type="checkbox"
                  checked={analyticsDraft && !gpcActive}
                  disabled={gpcActive}
                  onChange={(event) =>
                    setAnalyticsDraft(event.currentTarget.checked)
                  }
                  className="mt-1 size-4 accent-sky-400"
                />
              </label>
              <p className="text-xs leading-5 text-white/45">
                {m.privacy_other_categories()}
              </p>
            </div>
          ) : null}
          <div className="mt-5 flex flex-wrap gap-2">
            <button
              type="button"
              onClick={() => savePreferences(false)}
              className="min-h-10 rounded-full border border-white/20 px-4 text-sm font-medium text-white/80 transition hover:border-white/40 hover:text-white"
            >
              {m.privacy_reject()}
            </button>
            {settingsOpen ? (
              <button
                type="button"
                onClick={() => savePreferences(analyticsDraft)}
                className="min-h-10 rounded-full border border-white/20 px-4 text-sm font-medium text-white/80 transition hover:border-white/40 hover:text-white"
              >
                {m.privacy_save()}
              </button>
            ) : (
              <button
                type="button"
                onClick={() => {
                  setAnalyticsDraft(false);
                  setSettingsOpen(true);
                }}
                className="min-h-10 rounded-full border border-white/20 px-4 text-sm font-medium text-white/80 transition hover:border-white/40 hover:text-white"
              >
                {m.privacy_customize()}
              </button>
            )}
            <button
              type="button"
              onClick={() => savePreferences(true)}
              disabled={gpcActive}
              className="min-h-10 rounded-full border border-white/20 px-4 text-sm font-medium text-white/80 transition hover:border-white/40 hover:text-white disabled:cursor-not-allowed disabled:opacity-50"
            >
              {m.privacy_accept()}
            </button>
          </div>
        </aside>
      ) : (
        <button
          type="button"
          onClick={() => {
            setAnalyticsDraft(preferences?.analytics === true && !gpcActive);
            setSettingsOpen(true);
          }}
          style={{ bottom: `${12 + footerOffset}px` }}
          className="fixed right-3 z-40 rounded-full border border-white/10 bg-zinc-950/80 px-3 py-2 font-mono text-[10px] tracking-wide text-white/45 backdrop-blur transition-[bottom] duration-300 ease-out hover:border-white/25 hover:text-white/80 motion-reduce:transition-none"
        >
          {m.analytics_settings()}
        </button>
      )}
    </>
  );
}
