import { createFileRoute } from '@tanstack/react-router';
import { m } from '../paraglide/messages.js';
import { getLocale, localizeHref } from '../paraglide/runtime.js';
import { createSeoHead } from '../lib/seo.js';
import { SiteHeader } from '../components/SiteHeader.js';
import { HeroBackdrop } from '../components/HeroBackdrop.js';

export const Route = createFileRoute('/terms')({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';
    return createSeoHead({
      locale,
      title: m.terms_page_title(),
      description: m.terms_page_description(),
      canonicalPath: isEnglish ? '/en/terms' : '/terms',
      portuguesePath: '/terms',
      englishPath: '/en/terms',
      imageAlt: m.terms_page_image_alt(),
      imagePath: `/social-card-terms-${locale}.svg`,
      imageMimeType: 'image/svg+xml',
      breadcrumbs: [
        { name: m.nav_home(), path: isEnglish ? '/en' : '/' },
        {
          name: m.terms_page_title(),
          path: isEnglish ? '/en/terms' : '/terms',
        },
      ],
    });
  },
  component: TermsPage,
});

const sections = [
  ['scope', 'terms_scope_title', 'terms_scope_copy'],
  ['acceptance', 'terms_acceptance_title', 'terms_acceptance_copy'],
  ['eligibility', 'terms_eligibility_title', 'terms_eligibility_copy'],
  ['accounts', 'terms_accounts_title', 'terms_accounts_copy'],
  ['publication', 'terms_publication_title', 'terms_publication_copy'],
  ['content', 'terms_content_title', 'terms_content_copy'],
  [
    'responsibility',
    'terms_user_responsibility_title',
    'terms_user_responsibility_copy',
  ],
  ['rules', 'terms_rules_title', 'terms_rules_copy'],
  ['moderation', 'terms_moderation_title', 'terms_moderation_copy'],
  ['privacy', 'terms_privacy_title', 'terms_privacy_copy'],
  ['third-parties', 'terms_third_party_title', 'terms_third_party_copy'],
  ['intellectual-property', 'terms_ip_title', 'terms_ip_copy'],
  ['availability', 'terms_service_title', 'terms_service_copy'],
  ['law', 'terms_law_title', 'terms_law_copy'],
  ['changes', 'terms_changes_title', 'terms_changes_copy'],
  ['contact', 'terms_contact_title', 'terms_contact_copy'],
] as const;

function TermsPage() {
  const isEnglish = getLocale() === 'en';

  return (
    <main className="min-h-screen overflow-hidden bg-[#09090b] text-white">
      <SiteHeader activePath="/terms" />
      <section className="relative isolate border-y border-white/10 bg-[#101012]">
        <HeroBackdrop
          primaryColor="rgba(56, 189, 248, 0.26)"
          secondaryColor="rgba(168, 85, 247, 0.17)"
        />
        <div className="mx-auto max-w-5xl px-5 py-14 sm:px-8 sm:py-16">
          <p className="font-mono text-[10px] tracking-[.28em] text-sky-300 uppercase">
            {m.terms_page_kicker()}
          </p>
          <h1 className="font-display mt-4 max-w-3xl text-4xl leading-[1.02] font-semibold tracking-[-.06em] sm:text-5xl lg:text-6xl">
            {m.terms_page_title()}
          </h1>
          <p className="mt-5 max-w-2xl text-base leading-7 text-white/60 sm:text-lg sm:leading-8">
            {m.terms_page_description()}
          </p>
          <p className="mt-4 font-mono text-[10px] tracking-[.12em] text-white/40 uppercase">
            {m.terms_updated()}
          </p>
        </div>
      </section>
      <article className="mx-auto max-w-5xl px-5 py-9 sm:px-8 sm:py-12">
        {sections.map(([id, titleKey, copyKey]) => (
          <section
            key={id}
            id={id}
            className="scroll-mt-8 border-t border-white/10 py-7 first:border-0 first:pt-0"
          >
            <h2 className="font-display text-xl font-semibold text-white">
              {m[titleKey]()}
            </h2>
            <p className="mt-3 max-w-3xl text-sm leading-7 text-white/65 sm:text-base">
              {m[copyKey]()}
            </p>
          </section>
        ))}
        <p className="border-t border-white/10 pt-6 text-sm leading-7 text-white/65">
          {m.terms_privacy_link_prefix()}{' '}
          <a
            href={localizeHref('/privacy')}
            className="text-sky-300 underline underline-offset-4 hover:text-sky-200"
          >
            {m.privacy_page_title()}
          </a>
          .
        </p>
      </article>
      <footer className="border-t border-white/10 px-5 py-6 text-center font-mono text-[9px] tracking-[.16em] text-white/35 uppercase">
        <a
          href={isEnglish ? '/en' : '/'}
          className="transition hover:text-sky-300"
        >
          {m.site_name()}
        </a>
        {' · '}
        <a
          href={localizeHref('/privacy')}
          className="transition hover:text-sky-300"
        >
          {m.privacy_page_title()}
        </a>
      </footer>
    </main>
  );
}
