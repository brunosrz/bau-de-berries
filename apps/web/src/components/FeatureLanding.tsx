import { ArrowLeft } from 'lucide-react';
import { FallbackImage } from './FallbackImage.js';
import { HeroBackdrop } from './HeroBackdrop.js';
import { m } from '../paraglide/messages.js';
import { localizeHref } from '../paraglide/runtime.js';
import { SiteHeader } from './SiteHeader.js';

type FeatureLandingProps = {
  activePath: '/social' | '/store' | '/compilado' | '/podcast';
  kicker: string;
  title: string;
  description: string;
  accent: 'sky' | 'amber' | 'violet' | 'coral';
  image: string;
  pngFallback: string;
  imageAlt: string;
};

const accentStyles = {
  sky: {
    kicker: 'text-sky-300',
    primaryColor: 'rgba(56, 125, 190, 0.18)',
    secondaryColor: 'rgba(207, 67, 71, 0.1)',
    halo: 'bg-sky-400/10',
  },
  amber: {
    kicker: 'text-amber-200',
    primaryColor: 'rgba(217, 145, 46, 0.18)',
    secondaryColor: 'rgba(207, 67, 71, 0.1)',
    halo: 'bg-amber-400/10',
  },
  violet: {
    kicker: 'text-violet-300',
    primaryColor: 'rgba(117, 66, 170, 0.18)',
    secondaryColor: 'rgba(94, 78, 150, 0.1)',
    halo: 'bg-violet-400/10',
  },
  coral: {
    kicker: 'text-rose-300',
    primaryColor: 'rgba(251, 113, 133, 0.3)',
    secondaryColor: 'rgba(249, 115, 22, 0.2)',
    halo: 'bg-rose-400/10',
  },
} satisfies Record<FeatureLandingProps['accent'], Record<string, string>>;

export function FeatureLanding({
  activePath,
  kicker,
  title,
  description,
  accent,
  image,
  pngFallback,
  imageAlt,
}: FeatureLandingProps) {
  const styles = accentStyles[accent];

  return (
    <main className="min-h-screen overflow-hidden bg-[#09090b] text-white">
      <SiteHeader activePath={activePath} />
      <section className="relative isolate min-h-[calc(100svh-5rem)] border-y border-white/10 bg-[#101012]">
        <HeroBackdrop
          primaryColor={styles.primaryColor}
          secondaryColor={styles.secondaryColor}
        />
        <div className="mx-auto grid min-h-[calc(100svh-5rem)] max-w-7xl items-center gap-12 px-5 py-16 sm:px-8 lg:grid-cols-[minmax(0,1fr)_20rem] lg:py-20">
          <div className="max-w-3xl">
            <p
              className={`font-mono text-[10px] tracking-[.28em] uppercase ${styles.kicker}`}
            >
              {kicker}
            </p>
            <h1 className="font-display mt-5 text-4xl leading-[1.04] font-semibold tracking-[-.065em] text-white sm:text-5xl lg:text-6xl">
              {title}
            </h1>
            <p className="mt-6 max-w-2xl text-base leading-7 text-white/60 sm:text-lg sm:leading-8">
              {description}
            </p>
            <a
              href={localizeHref('/')}
              className="mt-9 inline-flex min-h-12 items-center gap-2 rounded-full bg-white px-5 py-3 text-sm font-semibold text-zinc-950 transition hover:-translate-y-0.5 hover:bg-sky-100"
            >
              <ArrowLeft size={16} /> {m.feature_home_cta()}
            </a>
          </div>
          <div className="relative mx-auto w-full max-w-lg justify-self-center">
            <div
              aria-hidden="true"
              className={`absolute inset-12 rounded-full blur-3xl ${styles.halo}`}
            />
            <FallbackImage
              webpSrc={image}
              pngSrc={pngFallback}
              alt={imageAlt}
              className="relative w-full drop-shadow-[0_28px_45px_rgba(0,0,0,.38)]"
              fetchPriority="high"
            />
          </div>
        </div>
      </section>
    </main>
  );
}
