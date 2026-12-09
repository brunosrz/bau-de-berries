import { createFileRoute } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import { ExternalLink, ShieldCheck } from 'lucide-react';
import { m } from '../paraglide/messages.js';
import { getLocale, localizeHref } from '../paraglide/runtime.js';
import { openPrivacySettings } from '../components/PrivacyConsent.js';
import { createSeoHead } from '../lib/seo.js';
import { SiteHeader } from '../components/SiteHeader.js';
import { HeroBackdrop } from '../components/HeroBackdrop.js';

export const Route = createFileRoute('/privacy')({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';
    return createSeoHead({
      locale,
      title: m.privacy_page_title(),
      description: m.privacy_page_description(),
      canonicalPath: isEnglish ? '/en/privacy' : '/privacy',
      portuguesePath: '/privacy',
      englishPath: '/en/privacy',
      imageAlt: m.privacy_page_image_alt(),
      imagePath: `/social-card-privacy-${locale}.png`,
      breadcrumbs: [
        { name: isEnglish ? 'Home' : 'Início', path: isEnglish ? '/en' : '/' },
        {
          name: m.privacy_page_title(),
          path: isEnglish ? '/en/privacy' : '/privacy',
        },
      ],
    });
  },
  component: PrivacyPage,
});

function PolicySection({
  title,
  children,
  id,
}: {
  title: string;
  children: ReactNode;
  id?: string;
}) {
  return (
    <section
      id={id}
      className="scroll-mt-8 border-t border-white/10 py-7 first:border-0 first:pt-0"
    >
      <h2 className="font-display text-xl font-semibold text-white">{title}</h2>
      <div className="mt-3 max-w-3xl space-y-3 text-sm leading-7 text-white/65 sm:text-base">
        {children}
      </div>
    </section>
  );
}

function PrivacyPage() {
  const homeHref = localizeHref('/');

  return (
    <main className="min-h-screen overflow-hidden">
      <SiteHeader activePath="/privacy" />
      <section className="relative isolate border-y border-white/10 bg-[#101012]">
        <HeroBackdrop
          primaryColor="rgba(56, 189, 248, 0.26)"
          secondaryColor="rgba(20, 184, 166, 0.17)"
        />
        <div className="mx-auto max-w-5xl px-5 py-14 sm:px-8 sm:py-16">
          <p className="font-mono text-[10px] tracking-[.28em] text-sky-300 uppercase">
            {m.privacy_page_kicker()}
          </p>
          <h1 className="font-display mt-4 max-w-3xl text-4xl leading-[1.02] font-semibold tracking-[-.06em] text-white sm:text-5xl lg:text-6xl">
            {m.privacy_page_title()}
          </h1>
          <p className="mt-5 max-w-2xl text-base leading-7 text-white/60 sm:text-lg sm:leading-8">
            {m.privacy_page_description()}
          </p>
          <p className="mt-4 font-mono text-[10px] tracking-[.12em] text-white/40 uppercase">
            {m.privacy_updated()}
          </p>
        </div>
      </section>
      <article className="mx-auto max-w-5xl px-5 py-9 sm:px-8 sm:py-12">
        <div className="mb-7 flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-sky-300/20 bg-sky-300/[.05] p-5">
          <div className="flex items-start gap-3">
            <ShieldCheck className="mt-0.5 shrink-0 text-sky-300" size={20} />
            <div>
              <h2 className="text-sm font-semibold text-white">
                {m.privacy_center_title()}
              </h2>
              <p className="mt-1 max-w-2xl text-sm leading-6 text-white/60">
                {m.privacy_center_copy()}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={openPrivacySettings}
            className="min-h-10 rounded-full bg-sky-400 px-4 text-sm font-semibold text-zinc-950 transition hover:bg-sky-300"
          >
            {m.privacy_manage_button()}
          </button>
        </div>
        <PolicySection title={m.privacy_scope_title()}>
          <p>{m.privacy_scope_copy()}</p>
        </PolicySection>
        <PolicySection id="donations" title={m.privacy_donations_title()}>
          <p>{m.privacy_donations_copy()}</p>
        </PolicySection>
        <PolicySection title={m.privacy_controller_title()}>
          <p>{m.privacy_controller_copy()}</p>
          <p>
            <a
              className="text-sky-300 underline underline-offset-4"
              href="mailto:bruno.soarxz@gmail.com"
            >
              bruno.soarxz@gmail.com
            </a>
          </p>
        </PolicySection>
        <PolicySection title={m.privacy_data_title()}>
          <p>{m.privacy_data_copy()}</p>
          <p>{m.privacy_data_contact_copy()}</p>
          <p>{m.privacy_legal_basis_copy()}</p>
        </PolicySection>
        <PolicySection id="cookies" title={m.privacy_cookies_title()}>
          <p>{m.privacy_cookies_copy()}</p>
          <ul className="list-disc space-y-2 pl-5">
            <li>{m.privacy_cookie_necessary()}</li>
            <li>{m.privacy_cookie_analytics()}</li>
          </ul>
          <p>{m.privacy_cookie_storage()}</p>
        </PolicySection>
        <PolicySection id="whatsapp" title={m.privacy_whatsapp_title()}>
          <p>{m.privacy_whatsapp_copy()}</p>
          <p>{m.privacy_whatsapp_visibility()}</p>
          <a
            className="inline-flex items-center gap-1 text-sky-300 underline underline-offset-4"
            href="https://www.whatsapp.com/legal/privacy-policy"
            target="_blank"
            rel="noreferrer"
          >
            {m.privacy_whatsapp_policy()} <ExternalLink size={13} />
          </a>
        </PolicySection>
        <PolicySection title={m.privacy_sharing_title()}>
          <p>{m.privacy_sharing_copy()}</p>
        </PolicySection>
        <PolicySection title={m.privacy_retention_title()}>
          <p>{m.privacy_retention_copy()}</p>
        </PolicySection>
        <PolicySection id="rights" title={m.privacy_rights_title()}>
          <p>{m.privacy_rights_copy()}</p>
          <p>{m.privacy_rights_request()}</p>
        </PolicySection>
        <PolicySection id="future" title={m.privacy_future_title()}>
          <p>{m.privacy_future_copy()}</p>
        </PolicySection>
        <PolicySection title={m.privacy_changes_title()}>
          <p>{m.privacy_changes_copy()}</p>
        </PolicySection>
      </article>
      <footer className="border-t border-white/10 px-5 py-6 text-center font-mono text-[9px] tracking-[.16em] text-white/35 uppercase">
        <a href={homeHref} className="transition hover:text-sky-300">
          {m.site_name()}
        </a>{' '}
        · {m.privacy_updated()} ·{' '}
        <a
          href={localizeHref('/terms')}
          className="transition hover:text-sky-300"
        >
          {m.terms_page_title()}
        </a>
      </footer>
    </main>
  );
}
