import { ArrowLeft } from 'lucide-react';
import { FallbackImage } from './FallbackImage.js';
import { m } from '../paraglide/messages.js';
import { localizeHref } from '../paraglide/runtime.js';
import { SiteHeader } from './SiteHeader.js';

type FeatureLandingProps = {
  activePath: '/forum' | '/store' | '/compilado' | '/podcast';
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
    glow: 'bg-[radial-gradient(ellipse_at_78%_45%,rgba(56,189,248,.22),transparent_37%),radial-gradient(ellipse_at_12%_78%,rgba(20,184,166,.15),transparent_32%),#101012]',
    halo: 'bg-sky-400/10',
  },
  amber: {
    kicker: 'text-amber-200',
    glow: 'bg-[radial-gradient(ellipse_at_78%_45%,rgba(251,191,36,.22),transparent_37%),radial-gradient(ellipse_at_12%_78%,rgba(244,63,94,.15),transparent_32%),#101012]',
    halo: 'bg-amber-400/10',
  },
  violet: {
    kicker: 'text-violet-300',
    glow: 'bg-[radial-gradient(ellipse_at_78%_45%,rgba(139,92,246,.22),transparent_37%),radial-gradient(ellipse_at_12%_78%,rgba(59,130,246,.15),transparent_32%),#101012]',
    halo: 'bg-violet-400/10',
  },
  coral: {
    kicker: 'text-rose-300',
    glow: 'bg-[radial-gradient(ellipse_at_78%_45%,rgba(251,113,133,.22),transparent_37%),radial-gradient(ellipse_at_12%_78%,rgba(249,115,22,.15),transparent_32%),#101012]',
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
      <section
        className={`relative isolate min-h-[calc(100svh-5rem)] border-y border-white/10 ${styles.glow}`}
      >
        <div className="mx-auto grid min-h-[calc(100svh-5rem)] max-w-7xl items-center gap-12 px-5 py-16 sm:px-8 lg:grid-cols-[minmax(0,1fr)_20rem] lg:py-20">
          <div className="max-w-3xl">
            <p
              className={`font-mono text-[10px] tracking-[.28em] uppercase ${styles.kicker}`}
            >
              {kicker}
            </p>
            <h1 className="font-display mt-5 text-4xl leading-[1.04] font-semibold tracking-[-.065em] text-white sm:text-6xl lg:text-7xl">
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
