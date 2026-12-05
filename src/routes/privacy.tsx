import { createFileRoute } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import { ArrowLeft, ExternalLink, ShieldCheck } from 'lucide-react';
import { m } from '../paraglide/messages.js';
import { getLocale, localizeHref } from '../paraglide/runtime.js';
import { openPrivacySettings } from '../components/PrivacyConsent.js';
import { createSeoHead } from '../lib/seo.js';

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
      imageAlt: m.meta_image_alt(),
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
  const isEnglish = getLocale() === 'en';
  const homeHref = localizeHref('/');

  return (
    <main className="min-h-screen overflow-hidden">
      <header className="mx-auto flex w-full max-w-5xl items-center justify-between px-5 py-5 sm:px-8">
        <a
          href={homeHref}
          className="inline-flex items-center gap-2 text-sm text-white/65 transition hover:text-white"
        >
          <ArrowLeft size={15} />
          {m.page_roadmap_back_home()}
        </a>
        <a
          href={localizeHref('/privacy', { locale: isEnglish ? 'pt' : 'en' })}
          className="rounded-full border border-white/15 px-3 py-1.5 font-mono text-[10px] tracking-widest text-white/75 uppercase transition hover:border-sky-300 hover:text-sky-200"
        >
          {isEnglish ? 'PT' : 'EN'}
        </a>
      </header>
      <section className="relative isolate border-y border-white/10 bg-[radial-gradient(ellipse_at_80%_0%,rgba(54,123,190,0.16),transparent_45%),#101012]">
        <div className="mx-auto max-w-5xl px-5 py-14 sm:px-8 sm:py-16">
          <p className="font-mono text-[10px] tracking-[.28em] text-sky-300 uppercase">
            {m.privacy_page_kicker()}
          </p>
          <h1 className="font-display mt-4 max-w-3xl text-4xl leading-[1.02] font-semibold tracking-[-.06em] text-white sm:text-6xl">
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
          Desenvolvedores de Jogos
        </a>{' '}
        · {m.privacy_updated()}
      </footer>
    </main>
  );
}
