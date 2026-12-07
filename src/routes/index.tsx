import { createFileRoute } from '@tanstack/react-router';
import { ArrowDown, ArrowUpRight } from 'lucide-react';
import { FallbackImage } from '../components/FallbackImage.js';
import { SiteHeader } from '../components/SiteHeader.js';
import { createSeoHead } from '../lib/seo.js';
import { m } from '../paraglide/messages.js';
import { getLocale, localizeHref } from '../paraglide/runtime.js';
import { HeroBackdrop } from '../components/HeroBackdrop.js';

export const Route = createFileRoute('/')({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';

    return createSeoHead({
      locale,
      title: m.meta_title(),
      description: m.meta_description(),
      canonicalPath: isEnglish ? '/en' : '/',
      portuguesePath: '/',
      englishPath: '/en',
      imageAlt: m.meta_image_alt(),
      imagePath: `/social-card-home-${locale}.png`,
    });
  },
  component: Home,
});

type HomeFeature = {
  id: string;
  path:
    | '/about'
    | '/forum'
    | '/store'
    | '/compilado'
    | '/podcast'
    | '/contributions';
  number: string;
  title: string;
  description: string;
  cta: string;
  image: string;
  pngFallback: string;
  alt: string;
  accent: 'sky' | 'amber' | 'violet' | 'emerald' | 'coral';
};

function Home() {
  const features: HomeFeature[] = [
    {
      id: 'loja',
      path: '/store',
      number: '01',
      title: m.home_store_title(),
      description: m.home_store_copy(),
      cta: m.home_store_cta(),
      image: '/images/platform/store-discovery.webp',
      pngFallback: '/images/platform/store-discovery.png',
      alt: m.home_store_image_alt(),
      accent: 'amber',
    },
    {
      id: 'forum',
      path: '/forum',
      number: '02',
      title: m.home_forum_title(),
      description: m.home_forum_copy(),
      cta: m.home_forum_cta(),
      image: '/images/platform/forum-feedback.webp',
      pngFallback: '/images/platform/forum-feedback.png',
      alt: m.home_forum_image_alt(),
      accent: 'sky',
    },
    {
      id: 'publicacao',
      path: '/forum',
      number: '03',
      title: m.home_publish_title(),
      description: m.home_publish_copy(),
      cta: m.home_publish_cta(),
      image: '/images/platform/project-publishing.webp',
      pngFallback: '/images/platform/project-publishing.png',
      alt: m.home_publish_image_alt(),
      accent: 'emerald',
    },
    {
      id: 'compilado',
      path: '/compilado',
      number: '04',
      title: m.home_compilation_title(),
      description: m.home_compilation_copy(),
      cta: m.home_compilation_cta(),
      image: '/images/platform/weekly-editorial.webp',
      pngFallback: '/images/platform/weekly-editorial.png',
      alt: m.home_compilation_image_alt(),
      accent: 'violet',
    },
    {
      id: 'podcast',
      path: '/podcast',
      number: '05',
      title: m.home_podcast_title(),
      description: m.home_podcast_copy(),
      cta: m.home_podcast_cta(),
      image: '/images/platform/podcast.webp',
      pngFallback: '/images/platform/podcast.png',
      alt: m.home_podcast_image_alt(),
      accent: 'coral',
    },
    {
      id: 'sobre',
      path: '/about',
      number: '06',
      title: m.home_about_title(),
      description: m.home_about_copy(),
      cta: m.home_about_cta(),
      image: '/images/platform/community-testing.webp',
      pngFallback: '/images/platform/community-testing.png',
      alt: m.home_about_image_alt(),
      accent: 'sky',
    },
    {
      id: 'apoio',
      path: '/contributions',
      number: '07',
      title: m.home_contributions_title(),
      description: m.home_contributions_copy(),
      cta: m.home_contributions_cta(),
      image: '/images/platform/community-testing.webp',
      pngFallback: '/images/platform/community-testing.png',
      alt: m.home_contributions_image_alt(),
      accent: 'emerald',
    },
  ];

  return (
    <main className="overflow-hidden bg-[#09090b] text-white">
      <SiteHeader activePath="/" />

      <section className="relative isolate overflow-hidden border-y border-white/10 bg-[#101012]">
        <HeroBackdrop
          primaryColor="rgba(139, 92, 246, 0.2)"
          secondaryColor="rgba(249, 115, 22, 0.15)"
        />
        <div className="mx-auto grid min-h-[min(760px,calc(100svh-5rem))] max-w-7xl items-center gap-8 px-5 py-14 sm:px-8 lg:grid-cols-[minmax(0,1.3fr)_minmax(18rem,.7fr)] lg:gap-4 lg:py-16">
          <div className="relative z-10 max-w-3xl">
            <p className="font-mono text-[10px] tracking-[.28em] text-sky-300 uppercase sm:text-xs">
              {m.home_kicker()}
            </p>
            <h1 className="font-display mt-5 text-4xl leading-[.98] font-semibold tracking-[-.075em] text-white sm:text-5xl lg:text-6xl">
              <span className="block">{m.home_title_line_one()}</span>
              <span className="mt-2 block bg-gradient-to-r from-amber-200 via-rose-300 to-violet-300 bg-clip-text text-transparent">
                {m.home_title_line_two()}
              </span>
            </h1>
            <p className="mt-6 max-w-xl text-base leading-7 text-white/65 sm:text-lg sm:leading-8">
              {m.home_intro()}
            </p>
            <div className="mt-8 flex flex-wrap items-center gap-3">
              <a
                href="#plataforma"
                className="inline-flex min-h-12 items-center gap-3 rounded-full bg-white px-5 py-3 text-sm font-semibold text-zinc-950 transition hover:-translate-y-0.5 hover:bg-amber-100"
              >
                {m.home_explore_cta()} <ArrowDown size={16} />
              </a>
              <a
                href={localizeHref('/store')}
                className="inline-flex min-h-12 items-center gap-2 rounded-full border border-amber-200/35 bg-amber-200/[.08] px-5 py-3 text-sm font-semibold text-amber-100 transition hover:-translate-y-0.5 hover:bg-amber-200/[.14]"
              >
                {m.home_store_cta()} <ArrowUpRight size={15} />
              </a>
            </div>
          </div>

          <div className="relative mx-auto w-full max-w-xl">
            <div
              aria-hidden="true"
              className="absolute inset-10 rounded-full bg-orange-400/10 blur-3xl"
            />
            <FallbackImage
              webpSrc="/images/platform/home-developer.webp"
              pngSrc="/images/platform/home-developer.png"
              alt={m.home_hero_image_alt()}
              className="relative w-full drop-shadow-[0_30px_45px_rgba(0,0,0,.38)]"
              fetchPriority="high"
            />
          </div>
        </div>
      </section>

      <section
        id="plataforma"
        className="mx-auto max-w-7xl scroll-mt-8 px-5 pt-20 sm:px-8 sm:pt-28"
      >
        <p className="font-mono text-[10px] tracking-[.28em] text-white/40 uppercase">
          {m.home_platform_kicker()}
        </p>
        <h2 className="font-display mt-3 max-w-3xl text-3xl leading-tight font-semibold tracking-[-.065em] text-white sm:text-5xl">
          {m.home_platform_title()}
        </h2>
        <p className="mt-4 max-w-2xl text-sm leading-7 text-white/55 sm:text-base sm:leading-8">
          {m.home_platform_copy()}
        </p>
      </section>

      <div className="mx-auto max-w-7xl px-5 pb-16 sm:px-8 sm:pb-24">
        {features.map((feature) => (
          <HomeFeatureSection key={feature.id} feature={feature} />
        ))}
      </div>

      <footer className="mx-auto flex max-w-7xl flex-col items-center justify-between gap-3 border-t border-white/10 px-5 py-7 text-center font-mono text-[9px] tracking-[.16em] text-white/35 uppercase sm:flex-row sm:px-8 sm:text-left">
        <span>Desenvolvedores de Jogos — {m.footer_line()}</span>
        <div className="flex flex-wrap items-center justify-center gap-5 sm:justify-end">
          <a
            href={localizeHref('/roadmap')}
            className="transition hover:text-sky-300"
          >
            {m.nav_roadmap()}
          </a>
          <a
            href={localizeHref('/privacy')}
            className="transition hover:text-sky-300"
          >
            {m.privacy_page_title()}
          </a>
          <span>{m.footer_signoff()}</span>
        </div>
      </footer>
    </main>
  );
}

function HomeFeatureSection({ feature }: { feature: HomeFeature }) {
  const cardStyles = {
    sky: 'border-sky-300/15 bg-sky-300/[.035]',
    amber: 'border-amber-200/20 bg-amber-200/[.04]',
    violet: 'border-violet-300/15 bg-violet-300/[.035]',
    emerald: 'border-emerald-300/15 bg-emerald-300/[.035]',
    coral: 'border-rose-300/15 bg-rose-300/[.035]',
  } satisfies Record<HomeFeature['accent'], string>;

  const buttonStyles = {
    sky: 'border-sky-300/20 bg-sky-300/[.06]',
    amber: 'border-amber-200/25 bg-amber-200/[.07]',
    violet: 'border-violet-300/20 bg-violet-300/[.06]',
    emerald: 'border-emerald-300/20 bg-emerald-300/[.06]',
    coral: 'border-rose-300/20 bg-rose-300/[.06]',
  } satisfies Record<HomeFeature['accent'], string>;

  return (
    <section
      id={feature.id}
      className={`my-5 grid scroll-mt-8 items-center gap-6 overflow-hidden rounded-[2rem] border px-5 py-8 sm:my-8 sm:px-10 sm:py-12 md:grid-cols-[minmax(0,1fr)_minmax(18rem,.8fr)] md:gap-10 ${cardStyles[feature.accent]}`}
    >
      <div className="order-2 md:order-1">
        <p
          className={`font-mono text-[10px] tracking-[.24em] uppercase ${feature.accent === 'amber' ? 'text-amber-200' : feature.accent === 'sky' ? 'text-sky-200' : feature.accent === 'violet' ? 'text-violet-200' : feature.accent === 'emerald' ? 'text-emerald-200' : 'text-rose-200'}`}
        >
          {feature.number} ·{' '}
          {feature.id === 'loja'
            ? m.nav_store()
            : feature.id === 'apoio'
              ? m.contributions_page_name()
              : feature.id === 'forum' || feature.id === 'publicacao'
                ? m.nav_forum()
                : feature.id === 'compilado'
                  ? m.nav_compilation()
                  : feature.id === 'podcast'
                    ? m.nav_podcast()
                    : m.nav_about()}
        </p>
        <h3 className="font-display mt-3 max-w-2xl text-2xl leading-tight font-semibold tracking-[-.055em] text-white sm:text-4xl">
          {feature.title}
        </h3>
        <p className="mt-3 max-w-2xl text-sm leading-7 text-white/60 sm:text-base sm:leading-8">
          {feature.description}
        </p>
        <a
          href={localizeHref(feature.path)}
          className={`mt-6 inline-flex min-h-11 w-fit items-center gap-2 rounded-full border px-4 py-2.5 text-sm font-semibold text-white/90 transition hover:-translate-y-0.5 hover:border-white/40 ${buttonStyles[feature.accent]}`}
        >
          {feature.cta} <ArrowUpRight size={15} />
        </a>
      </div>
      <div className="relative order-1 mx-auto w-full max-w-xl md:order-2">
        <div
          aria-hidden="true"
          className={`absolute inset-8 rounded-full blur-3xl ${feature.accent === 'amber' ? 'bg-amber-400/10' : feature.accent === 'sky' ? 'bg-sky-400/10' : feature.accent === 'violet' ? 'bg-violet-400/10' : feature.accent === 'emerald' ? 'bg-emerald-400/10' : 'bg-rose-400/10'}`}
        />
        <FallbackImage
          webpSrc={feature.image}
          pngSrc={feature.pngFallback}
          alt={feature.alt}
          loading="lazy"
          className="relative max-h-[23rem] w-full object-contain drop-shadow-[0_22px_35px_rgba(0,0,0,.28)]"
        />
      </div>
    </section>
  );
}
