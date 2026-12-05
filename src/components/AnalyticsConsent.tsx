import { useEffect, useRef, useState } from 'react';
import { useRouterState } from '@tanstack/react-router';
import { m } from '../paraglide/messages.js';

type ConsentChoice = 'granted' | 'denied' | 'unset';

declare global {
  interface Window {
    dataLayer?: IArguments[];
    gtag?: (...args: unknown[]) => void;
  }
}

const configuredMeasurementId = import.meta.env.VITE_GA_MEASUREMENT_ID;
const measurementId = /^G-[A-Z0-9]+$/.test(configuredMeasurementId ?? '')
  ? configuredMeasurementId
  : undefined;

export function AnalyticsConsent() {
  const pathname = useRouterState({
    select: (state) => state.location.pathname,
  });
  const [consent, setConsent] = useState<ConsentChoice | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const analyticsInitialized = useRef(false);

  useEffect(() => {
    try {
      const storedChoice = window.localStorage.getItem(
        'desenvolvedores-analytics-consent',
      );
      setConsent(
        storedChoice === 'granted' || storedChoice === 'denied'
          ? storedChoice
          : 'unset',
      );
    } catch {
      setConsent('unset');
    }
  }, []);

  useEffect(() => {
    if (
      !measurementId ||
      consent !== 'granted' ||
      analyticsInitialized.current
    ) {
      return;
    }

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

    const script = document.createElement('script');
    script.async = true;
    script.src = `https://www.googletagmanager.com/gtag/js?id=${measurementId}`;
    script.dataset.analytics = 'google-analytics';
    document.head.appendChild(script);
    analyticsInitialized.current = true;
  }, [consent]);

  useEffect(() => {
    if (consent !== 'granted' || !analyticsInitialized.current) return;

    window.gtag?.('event', 'page_view', {
      page_path: pathname,
      page_location: `${window.location.origin}${pathname}`,
      page_title: document.title,
    });
  }, [consent, pathname]);

  if (!measurementId) return null;

  function chooseConsent(choice: Exclude<ConsentChoice, 'unset'>) {
    if (analyticsInitialized.current) {
      window.gtag?.('consent', 'update', {
        analytics_storage: choice === 'granted' ? 'granted' : 'denied',
      });
    }

    try {
      window.localStorage.setItem('desenvolvedores-analytics-consent', choice);
    } catch {
      // The current choice still applies for this visit when storage is blocked.
    }
    setConsent(choice);
    setSettingsOpen(false);
  }

  const showPrompt = consent === 'unset' || settingsOpen;

  return (
    <>
      {showPrompt ? (
        <aside
          aria-labelledby="analytics-consent-title"
          className="fixed inset-x-4 bottom-4 z-50 mx-auto max-w-xl rounded-2xl border border-white/15 bg-zinc-950/95 p-5 text-white shadow-2xl shadow-black/40 backdrop-blur-xl sm:inset-x-6 sm:p-6"
        >
          <h2
            id="analytics-consent-title"
            className="font-display text-base font-semibold"
          >
            {m.analytics_consent_title()}
          </h2>
          <p className="mt-2 text-sm leading-6 text-white/65">
            {m.analytics_consent_copy()}
          </p>
          <div className="mt-4 flex flex-wrap justify-end gap-2">
            <button
              type="button"
              onClick={() => chooseConsent('denied')}
              className="min-h-10 rounded-full border border-white/15 px-4 text-sm text-white/75 transition hover:border-white/35 hover:text-white"
            >
              {m.analytics_consent_reject()}
            </button>
            <button
              type="button"
              onClick={() => chooseConsent('granted')}
              className="min-h-10 rounded-full bg-sky-400 px-4 text-sm font-semibold text-zinc-950 transition hover:bg-sky-300"
            >
              {m.analytics_consent_accept()}
            </button>
          </div>
        </aside>
      ) : consent === 'granted' || consent === 'denied' ? (
        <button
          type="button"
          onClick={() => setSettingsOpen(true)}
          className="fixed right-3 bottom-3 z-40 rounded-full border border-white/10 bg-zinc-950/80 px-3 py-2 font-mono text-[10px] tracking-wide text-white/45 backdrop-blur transition hover:border-white/25 hover:text-white/80"
        >
          {m.analytics_settings()}
        </button>
      ) : null}
    </>
  );
}
