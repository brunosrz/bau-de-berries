import { createFileRoute } from '@tanstack/react-router';
import { ArrowDownToLine, ExternalLink } from 'lucide-react';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';
import { createSeoHead } from '../lib/seo.js';
import { SiteHeader } from '../components/SiteHeader.js';
import { FallbackImage } from '../components/FallbackImage.js';
import { HeroBackdrop } from '../components/HeroBackdrop.js';

type GalleryAsset = {
  title: () => string;
  description: () => string;
  src: string;
  fallback?: string;
  format: string;
  download?: boolean;
  relatedFiles?: { src: string; label: string }[];
};

const brandAssets: GalleryAsset[] = [
  {
    title: () => m.gallery_asset_logo(),
    description: () => m.gallery_asset_logo_desc(),
    src: '/favicon.svg',
    format: 'SVG',
  },
  {
    title: () => m.gallery_asset_favicon(),
    description: () => m.gallery_asset_favicon_desc(),
    src: '/favicon-512x512.png',
    format: 'PNG · 512 × 512',
    relatedFiles: [
      { src: '/favicon-16x16.png', label: '16 × 16' },
      { src: '/favicon-32x32.png', label: '32 × 32' },
      { src: '/favicon-48x48.png', label: '48 × 48' },
      { src: '/favicon-192x192.png', label: '192 × 192' },
      { src: '/favicon.ico', label: 'ICO' },
    ],
  },
  {
    title: () => m.gallery_asset_app_icon(),
    description: () => m.gallery_asset_app_icon_desc(),
    src: '/apple-touch-icon.png',
    format: 'PNG · 180 × 180',
  },
];

const platformAssets: GalleryAsset[] = [
  {
    title: () => m.gallery_asset_home(),
    description: () => m.gallery_asset_home_desc(),
    src: '/images/platform/home-developer.webp',
    fallback: '/images/platform/home-developer.png',
    format: 'WebP / PNG',
  },
  {
    title: () => m.gallery_asset_community(),
    description: () => m.gallery_asset_community_desc(),
    src: '/images/platform/community-testing.webp',
    fallback: '/images/platform/community-testing.png',
    format: 'WebP / PNG',
  },
  {
    title: () => m.gallery_asset_forum(),
    description: () => m.gallery_asset_forum_desc(),
    src: '/images/platform/forum-feedback.webp',
    fallback: '/images/platform/forum-feedback.png',
    format: 'WebP / PNG',
  },
  {
    title: () => m.gallery_asset_store(),
    description: () => m.gallery_asset_store_desc(),
    src: '/images/platform/store-discovery.webp',
    fallback: '/images/platform/store-discovery.png',
    format: 'WebP / PNG',
  },
  {
    title: () => m.gallery_asset_publishing(),
    description: () => m.gallery_asset_publishing_desc(),
    src: '/images/platform/project-publishing.webp',
    fallback: '/images/platform/project-publishing.png',
    format: 'WebP / PNG',
  },
  {
    title: () => m.gallery_asset_editorial(),
    description: () => m.gallery_asset_editorial_desc(),
    src: '/images/platform/weekly-editorial.webp',
    fallback: '/images/platform/weekly-editorial.png',
    format: 'WebP / PNG',
  },
  {
    title: () => m.gallery_asset_podcast(),
    description: () => m.gallery_asset_podcast_desc(),
    src: '/images/platform/podcast.webp',
    fallback: '/images/platform/podcast.png',
    format: 'WebP / PNG',
  },
  {
    title: () => m.gallery_asset_home_social(),
    description: () => m.gallery_asset_social_crop_desc(),
    src: '/images/social/home-developer.jpg',
    format: 'JPEG',
  },
  {
    title: () => m.gallery_asset_forum_social(),
    description: () => m.gallery_asset_social_crop_desc(),
    src: '/images/social/forum-feedback.jpg',
    format: 'JPEG',
  },
  {
    title: () => m.gallery_asset_store_social(),
    description: () => m.gallery_asset_social_crop_desc(),
    src: '/images/social/store-discovery.jpg',
    format: 'JPEG',
  },
  {
    title: () => m.gallery_asset_editorial_social(),
    description: () => m.gallery_asset_social_crop_desc(),
    src: '/images/social/weekly-editorial.jpg',
    format: 'JPEG',
  },
  {
    title: () => m.gallery_asset_podcast_social(),
    description: () => m.gallery_asset_social_crop_desc(),
    src: '/images/social/podcast.jpg',
    format: 'JPEG',
  },
  {
    title: () => m.gallery_source_workshop(),
    description: () => m.gallery_source_workshop_desc(),
    src: '/brand/banners/assets/01-dev-gato-cafe.png',
    format: 'PNG',
  },
  {
    title: () => m.gallery_source_map(),
    description: () => m.gallery_source_map_desc(),
    src: '/brand/banners/assets/02-mapa-de-prototipo.png',
    format: 'PNG',
  },
  {
    title: () => m.gallery_source_print(),
    description: () => m.gallery_source_print_desc(),
    src: '/brand/banners/assets/03-impressao-independente.png',
    format: 'PNG',
  },
  {
    title: () => m.gallery_source_bazaar(),
    description: () => m.gallery_source_bazaar_desc(),
    src: '/brand/banners/assets/04-mesa-de-criacao.png',
    format: 'PNG',
  },
  {
    title: () => m.gallery_source_festival(),
    description: () => m.gallery_source_festival_desc(),
    src: '/brand/banners/assets/05-comunidade-festival.png',
    format: 'PNG',
  },
  {
    title: () => m.gallery_asset_legacy_hero(),
    description: () => m.gallery_asset_legacy_hero_desc(),
    src: '/hero-community.svg',
    format: 'SVG',
  },
];

const bannerAssets: GalleryAsset[] = [
  {
    title: () => m.gallery_banner_workshop(),
    description: () => m.gallery_banner_workshop_desc(),
    src: '/brand/banners/01-oficina-de-jogos.png',
    format: 'PNG · 1200 × 630',
    relatedFiles: [
      { src: '/brand/banners/01-oficina-de-jogos.svg', label: 'SVG' },
      {
        src: '/brand/banners/assets/01-dev-gato-cafe.png',
        label: m.gallery_source_art(),
      },
    ],
  },
  {
    title: () => m.gallery_banner_map(),
    description: () => m.gallery_banner_map_desc(),
    src: '/brand/banners/02-mapa-de-aventuras.png',
    format: 'PNG · 1200 × 630',
    relatedFiles: [
      { src: '/brand/banners/02-mapa-de-aventuras.svg', label: 'SVG' },
      {
        src: '/brand/banners/assets/02-mapa-de-prototipo.png',
        label: m.gallery_source_art(),
      },
    ],
  },
  {
    title: () => m.gallery_banner_print(),
    description: () => m.gallery_banner_print_desc(),
    src: '/brand/banners/03-impressao-independente.png',
    format: 'PNG · 1200 × 630',
    relatedFiles: [
      { src: '/brand/banners/03-impressao-independente.svg', label: 'SVG' },
      {
        src: '/brand/banners/assets/03-impressao-independente.png',
        label: m.gallery_source_art(),
      },
    ],
  },
  {
    title: () => m.gallery_banner_bazaar(),
    description: () => m.gallery_banner_bazaar_desc(),
    src: '/brand/banners/04-bazar-de-criadores.png',
    format: 'PNG · 1200 × 630',
    relatedFiles: [
      { src: '/brand/banners/04-bazar-de-criadores.svg', label: 'SVG' },
      {
        src: '/brand/banners/assets/04-mesa-de-criacao.png',
        label: m.gallery_source_art(),
      },
    ],
  },
  {
    title: () => m.gallery_banner_festival(),
    description: () => m.gallery_banner_festival_desc(),
    src: '/brand/banners/05-festival-de-jogos.png',
    format: 'PNG · 1200 × 630',
    relatedFiles: [
      { src: '/brand/banners/05-festival-de-jogos.svg', label: 'SVG' },
      {
        src: '/brand/banners/assets/05-comunidade-festival.png',
        label: m.gallery_source_art(),
      },
    ],
  },
];

const socialCards = [
  ['about', () => m.gallery_social_about()],
  ['home', () => m.gallery_social_home()],
  ['forum', () => m.gallery_social_forum()],
  ['store', () => m.gallery_social_store()],
  ['compilado', () => m.gallery_social_compilation()],
  ['podcast', () => m.gallery_social_podcast()],
  ['roadmap', () => m.gallery_social_roadmap()],
  ['privacy', () => m.gallery_social_privacy()],
] as const;

export const Route = createFileRoute('/gallery')({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';

    return createSeoHead({
      locale,
      title: m.gallery_page_title(),
      description: m.gallery_page_desc(),
      canonicalPath: isEnglish ? '/en/gallery' : '/gallery',
      portuguesePath: '/gallery',
      englishPath: '/en/gallery',
      imageAlt: m.gallery_page_image_alt(),
      imagePath: `/social-card-gallery-${locale}.png`,
      breadcrumbs: [
        { name: m.nav_home(), path: isEnglish ? '/en' : '/' },
        { name: m.nav_gallery(), path: isEnglish ? '/en/gallery' : '/gallery' },
      ],
    });
  },
  component: GalleryPage,
});

function GalleryPage() {
  return (
    <main className="min-h-screen overflow-hidden bg-[#09090b] text-white">
      <SiteHeader activePath="/gallery" />
      <section className="relative isolate border-b border-white/10 bg-[#101012]">
        <HeroBackdrop
          primaryColor="rgba(56, 189, 248, 0.18)"
          secondaryColor="rgba(167, 139, 250, 0.12)"
        />
        <div className="relative mx-auto max-w-7xl px-5 py-16 sm:px-8 sm:py-20">
          <p className="font-mono text-[10px] tracking-[.28em] text-sky-300 uppercase">
            {m.gallery_kicker()}
          </p>
          <h1 className="font-display mt-5 max-w-4xl text-4xl leading-[1.04] font-semibold tracking-[-.065em] text-white sm:text-5xl lg:text-6xl">
            {m.gallery_heading()}
          </h1>
          <p className="mt-6 max-w-2xl text-base leading-7 text-white/60 sm:text-lg sm:leading-8">
            {m.gallery_intro()}
          </p>
          <nav
            aria-label={m.gallery_sections_aria()}
            className="mt-8 flex flex-wrap gap-2"
          >
            <GallerySectionLink
              href="#brand"
              label={m.gallery_section_brand()}
            />
            <GallerySectionLink
              href="#illustrations"
              label={m.gallery_section_illustrations()}
            />
            <GallerySectionLink
              href="#banners"
              label={m.gallery_section_banners()}
            />
            <GallerySectionLink
              href="#social"
              label={m.gallery_section_social()}
            />
          </nav>
        </div>
      </section>

      <div className="mx-auto max-w-7xl space-y-20 px-5 py-16 sm:px-8 sm:py-20">
        <GallerySection
          id="brand"
          number="01"
          title={m.gallery_section_brand()}
          description={m.gallery_brand_intro()}
          assets={brandAssets}
          variant="compact"
        />
        <GallerySection
          id="illustrations"
          number="02"
          title={m.gallery_section_illustrations()}
          description={m.gallery_illustrations_intro()}
          assets={platformAssets}
        />
        <GallerySection
          id="banners"
          number="03"
          title={m.gallery_section_banners()}
          description={m.gallery_banners_intro()}
          assets={bannerAssets}
          variant="wide"
        />
        <section id="social" className="scroll-mt-8">
          <GallerySectionHeading
            number="04"
            title={m.gallery_section_social()}
            description={m.gallery_social_intro()}
          />
          <div className="mt-8 grid gap-6 sm:grid-cols-2 xl:grid-cols-3">
            {socialCards.flatMap(([page, label]) =>
              (['pt', 'en'] as const).map((locale) => {
                const src = `/social-card-${page}-${locale}.png`;
                return (
                  <article
                    key={`${page}-${locale}`}
                    className="overflow-hidden rounded-2xl border border-white/10 bg-white/[.025]"
                  >
                    <a href={src} target="_blank" rel="noreferrer">
                      <img
                        src={src}
                        alt={m.gallery_social_image_alt({
                          page: label(),
                          language:
                            locale === 'pt'
                              ? m.gallery_language_pt()
                              : m.gallery_language_en(),
                        })}
                        loading="lazy"
                        className="aspect-[1200/630] w-full object-cover"
                      />
                    </a>
                    <div className="flex items-center justify-between gap-3 px-4 py-3">
                      <div>
                        <h3 className="text-sm font-semibold text-white">
                          {label()}
                        </h3>
                        <p className="mt-1 font-mono text-[9px] tracking-[.16em] text-white/45 uppercase">
                          {locale === 'pt'
                            ? m.gallery_language_pt()
                            : m.gallery_language_en()}{' '}
                          · PNG · 1200 × 630
                        </p>
                      </div>
                      <div className="flex gap-1.5">
                        <AssetLink src={src} title={label()} download />
                        <AssetLink
                          src={`/social-card-${page}-${locale}.svg`}
                          title={label()}
                        />
                        <AssetLink
                          src={`/social-card-${page}-${locale}.webp`}
                          title={label()}
                          download
                        />
                      </div>
                    </div>
                  </article>
                );
              }),
            )}
          </div>
        </section>
      </div>
      <footer className="border-t border-white/10 px-5 py-7 text-center font-mono text-[9px] tracking-[.16em] text-white/35 uppercase">
        Desenvolvedores de Jogos — {m.gallery_footer()}
      </footer>
    </main>
  );
}

function GallerySectionLink({ href, label }: { href: string; label: string }) {
  return (
    <a
      href={href}
      className="rounded-full border border-white/15 px-4 py-2 text-xs text-white/65 transition hover:border-sky-300/50 hover:text-sky-200"
    >
      {label}
    </a>
  );
}

function GallerySectionHeading({
  number,
  title,
  description,
}: {
  number: string;
  title: string;
  description: string;
}) {
  return (
    <div className="max-w-3xl">
      <p className="font-mono text-[10px] tracking-[.24em] text-sky-300 uppercase">
        {number} · {m.gallery_collection_label()}
      </p>
      <h2 className="font-display mt-3 text-3xl font-semibold tracking-[-.06em] text-white sm:text-4xl">
        {title}
      </h2>
      <p className="mt-3 max-w-2xl text-sm leading-6 text-white/55 sm:text-base sm:leading-7">
        {description}
      </p>
    </div>
  );
}

function GallerySection({
  id,
  number,
  title,
  description,
  assets,
  variant = 'regular',
}: {
  id: string;
  number: string;
  title: string;
  description: string;
  assets: GalleryAsset[];
  variant?: 'compact' | 'regular' | 'wide';
}) {
  const gridClass =
    variant === 'compact'
      ? 'sm:grid-cols-2 lg:grid-cols-3'
      : variant === 'wide'
        ? 'md:grid-cols-2'
        : 'sm:grid-cols-2 lg:grid-cols-3';

  return (
    <section id={id} className="scroll-mt-8">
      <GallerySectionHeading
        number={number}
        title={title}
        description={description}
      />
      <div className={`mt-8 grid gap-6 ${gridClass}`}>
        {assets.map((asset) => (
          <article
            key={asset.src}
            className="overflow-hidden rounded-2xl border border-white/10 bg-white/[.025]"
          >
            <a
              href={asset.src}
              target="_blank"
              rel="noreferrer"
              className="grid aspect-[16/10] place-items-center overflow-hidden bg-gradient-to-br from-white/[.045] to-transparent p-5"
            >
              {asset.fallback ? (
                <FallbackImage
                  webpSrc={asset.src}
                  pngSrc={asset.fallback}
                  alt={asset.title()}
                  className="max-h-full w-full object-contain"
                  loading="lazy"
                />
              ) : (
                <img
                  src={asset.src}
                  alt={asset.title()}
                  loading="lazy"
                  className={
                    id === 'brand'
                      ? 'max-h-28 max-w-full object-contain'
                      : 'max-h-full w-full object-contain'
                  }
                />
              )}
            </a>
            <div className="flex items-start justify-between gap-3 border-t border-white/[.06] px-4 py-4">
              <div className="min-w-0">
                <h3 className="text-sm font-semibold text-white">
                  {asset.title()}
                </h3>
                <p className="mt-1 text-xs leading-5 text-white/50">
                  {asset.description()}
                </p>
                <p className="mt-2 font-mono text-[9px] tracking-[.15em] text-white/35 uppercase">
                  {asset.format}
                </p>
                {asset.relatedFiles?.length ? (
                  <div className="mt-3 flex flex-wrap gap-2">
                    {asset.relatedFiles.map((file) => (
                      <a
                        key={file.src}
                        href={file.src}
                        target="_blank"
                        rel="noreferrer"
                        className="rounded-full border border-white/10 px-2.5 py-1 font-mono text-[9px] text-white/55 transition hover:border-sky-300/40 hover:text-sky-200"
                      >
                        {file.label}
                      </a>
                    ))}
                  </div>
                ) : null}
              </div>
              <AssetLink
                src={asset.src}
                title={asset.title()}
                download={asset.download}
              />
            </div>
          </article>
        ))}
      </div>
    </section>
  );
}

function AssetLink({
  src,
  title,
  download = false,
}: {
  src: string;
  title: string;
  download?: boolean;
}) {
  return (
    <a
      href={src}
      target={download ? undefined : '_blank'}
      rel={download ? undefined : 'noreferrer'}
      download={download ? true : undefined}
      aria-label={m.gallery_open_asset({ title })}
      className="grid size-9 shrink-0 place-items-center rounded-full border border-white/15 text-white/65 transition hover:border-sky-300/50 hover:text-sky-200"
    >
      {download ? <ArrowDownToLine size={15} /> : <ExternalLink size={15} />}
    </a>
  );
}
