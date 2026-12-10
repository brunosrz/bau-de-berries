import { useEffect } from 'react';
import { createRoot } from 'react-dom/client';
import { ArrowUpRight, Globe2 } from 'lucide-react';
import { Button } from '@baudeberries/ui/button';
import { m } from './paraglide/messages.js';
import { getLocale, localizeHref } from './paraglide/runtime.js';
import './style.css';

function StoreLanding() {
  const locale = getLocale();
  const nextLocale = locale === 'pt' ? 'en' : 'pt';
  useEffect(() => {
    document.documentElement.lang = locale === 'pt' ? 'pt-BR' : 'en';
    document.title = m.page_store_title();
    let description = document.querySelector<HTMLMetaElement>(
      'meta[name="description"]',
    );
    if (!description) {
      description = document.createElement('meta');
      description.name = 'description';
      document.head.append(description);
    }
    description.content = m.page_store_hero_copy();
    let canonical = document.querySelector<HTMLLinkElement>(
      'link[rel="canonical"]',
    );
    if (!canonical) {
      canonical = document.createElement('link');
      canonical.rel = 'canonical';
      document.head.append(canonical);
    }
    canonical.href = `https://loja.baudeberries.com${locale === 'en' ? '/en/' : '/'}`;
  }, [locale]);
  return (
    <main className="min-h-screen bg-[#09090b] text-white">
      <header className="mx-auto flex max-w-7xl items-center justify-between gap-5 px-5 py-5 sm:px-8">
        <a
          href="https://www.baudeberries.com/"
          className="flex items-center gap-3 text-sm font-semibold"
        >
          <img
            src="https://www.baudeberries.com/favicon-48x48.png"
            alt=""
            className="size-9 rounded-lg"
          />
          {m.site_name()}
        </a>
        <nav className="flex items-center gap-2 text-sm text-white/65">
          <a href="https://www.baudeberries.com/">{m.nav_home()}</a>
          <a href="https://social.baudeberries.com">{m.nav_forum()}</a>
          <Button
            asChild
            className="rounded-full border-white/15 px-3 py-2 text-white/75"
          >
            <a
              href={localizeHref('/', { locale: nextLocale })}
              aria-label={m.language_toggle_aria({
                current: locale,
                target: nextLocale,
              })}
            >
              <Globe2 size={16} aria-hidden="true" /> {nextLocale.toUpperCase()}
            </a>
          </Button>
        </nav>
      </header>
      <section className="mx-auto grid max-w-7xl items-center gap-10 px-5 py-12 sm:px-8 lg:grid-cols-[1fr_1fr] lg:py-24">
        <div>
          <p className="font-mono text-[10px] tracking-[.28em] text-amber-200 uppercase">
            {m.page_store_kicker()}
          </p>
          <h1 className="mt-5 max-w-3xl text-4xl leading-tight font-semibold tracking-tight sm:text-6xl">
            {m.page_store_hero_title()}
          </h1>
          <p className="mt-6 max-w-2xl text-base leading-7 text-white/65">
            {m.page_store_hero_copy()}
          </p>
          <a
            href="https://www.baudeberries.com/forum"
            className="mt-8 inline-flex items-center gap-2 rounded-full bg-white px-5 py-3 text-sm font-semibold text-zinc-950"
          >
            {m.home_store_cta()} <ArrowUpRight size={17} aria-hidden="true" />
          </a>
        </div>
        <picture className="overflow-hidden rounded-3xl border border-white/10 bg-white/[.025]">
          <source
            srcSet="https://www.baudeberries.com/images/platform/store-discovery.webp"
            type="image/webp"
          />
          <img
            src="https://www.baudeberries.com/images/platform/store-discovery.png"
            alt={m.page_store_image_alt()}
            className="h-full max-h-[36rem] w-full object-cover"
          />
        </picture>
      </section>
    </main>
  );
}

createRoot(document.getElementById('root')!).render(<StoreLanding />);
