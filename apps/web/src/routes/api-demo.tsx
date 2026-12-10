import { useInfiniteQuery, useMutation, useQuery } from '@tanstack/react-query';
import { createFileRoute, Link } from '@tanstack/react-router';
import { useState } from 'react';
import { createSeoHead } from '../lib/seo.js';
import {
  echoValue,
  getBackendModules,
  getBackendCapabilities,
} from '@baudeberries/api-client/graphql';
import { m } from '../paraglide/messages.js';
import { getLocale, localizeHref } from '../paraglide/runtime.js';

export const Route = createFileRoute('/api-demo')({
  head: () => {
    const locale = getLocale();
    const seo = createSeoHead({
      locale,
      title: m.api_demo_title(),
      description: m.api_demo_description(),
      canonicalPath: '/api-demo',
      portuguesePath: '/api-demo',
      englishPath: '/api-demo',
      imageAlt: m.api_demo_title(),
      imagePath: `/social-card-home-${locale}.png`,
    });
    return {
      ...seo,
      meta: [...seo.meta, { name: 'robots', content: 'noindex, nofollow' }],
    };
  },
  component: ApiDemo,
});

function ApiDemo() {
  const [value, setValue] = useState<string>(m.api_demo_placeholder());
  const capabilities = useQuery({
    queryKey: ['backend-capabilities'],
    queryFn: getBackendCapabilities,
    retry: false,
  });
  const echo = useMutation({ mutationFn: echoValue });
  const modules = useInfiniteQuery({
    queryKey: ['backend-modules', 3],
    initialPageParam: null as string | null,
    queryFn: ({ pageParam }) =>
      getBackendModules({ first: 3, after: pageParam }),
    getNextPageParam: (lastPage) =>
      lastPage.backendModules.pageInfo.hasNextPage
        ? lastPage.backendModules.pageInfo.endCursor
        : undefined,
    retry: false,
  });

  return (
    <main className="min-h-screen bg-[#09090b] px-5 py-12 text-white sm:px-8">
      <div className="mx-auto max-w-3xl">
        <Link
          to={localizeHref('/')}
          className="text-sm text-sky-300 hover:text-sky-200"
        >
          {m.api_demo_home()}
        </Link>
        <p className="mt-10 font-mono text-xs tracking-[.2em] text-sky-300 uppercase">
          {m.api_demo_technology()}
        </p>
        <h1 className="font-display mt-3 text-4xl font-semibold tracking-tight">
          {m.api_demo_title()}
        </h1>
        <p className="mt-3 text-white/65">{m.api_demo_intro()}</p>

        <section className="mt-8 rounded-2xl border border-white/10 bg-white/[.03] p-6">
          <h2 className="text-lg font-semibold">{m.api_demo_description()}</h2>
          {capabilities.isPending ? (
            <p className="mt-4 text-white/60">{m.api_demo_loading()}</p>
          ) : null}
          {capabilities.isError ? (
            <div className="mt-4">
              <p role="alert" className="text-rose-200">
                {m.api_demo_error()}
              </p>
              <button
                type="button"
                onClick={() => void capabilities.refetch()}
                className="mt-3 rounded-full border border-white/20 px-4 py-2 text-sm hover:bg-white/10"
              >
                {m.api_demo_retry()}
              </button>
            </div>
          ) : null}
          {capabilities.data ? (
            <dl className="mt-5 grid gap-3 sm:grid-cols-3">
              <Capability
                label={m.api_demo_api()}
                value={capabilities.data.backendCapabilities.api}
              />
              <Capability
                label={m.api_demo_storage()}
                value={capabilities.data.backendCapabilities.persistence}
              />
              <Capability
                label={m.api_demo_objects()}
                value={capabilities.data.backendCapabilities.objectStorage}
              />
            </dl>
          ) : null}
        </section>

        <section className="mt-5 rounded-2xl border border-white/10 bg-white/[.03] p-6">
          <h2 className="text-lg font-semibold">{m.api_demo_modules()}</h2>
          {modules.data ? (
            <>
              <ul className="mt-4 grid gap-2 sm:grid-cols-3">
                {modules.data.pages
                  .flatMap((page) => page.backendModules.nodes)
                  .map((module) => (
                    <li
                      key={module.name}
                      className="rounded-lg border border-white/10 px-3 py-2 font-mono text-sm"
                    >
                      {module.name}{' '}
                      <span className="text-white/45">· {module.state}</span>
                    </li>
                  ))}
              </ul>
              {modules.hasNextPage ? (
                <button
                  type="button"
                  className="mt-4 rounded-full border border-white/20 px-4 py-2 text-sm hover:bg-white/10"
                  disabled={modules.isFetchingNextPage}
                  onClick={() => void modules.fetchNextPage()}
                >
                  {modules.isFetchingNextPage
                    ? m.api_demo_loading()
                    : m.api_demo_load_more()}
                </button>
              ) : null}
            </>
          ) : modules.isPending ? (
            <p className="mt-3 text-white/60">{m.api_demo_loading()}</p>
          ) : null}
        </section>

        <section className="mt-5 rounded-2xl border border-white/10 bg-white/[.03] p-6">
          <form
            onSubmit={(event) => {
              event.preventDefault();
              echo.mutate(value);
            }}
            className="grid gap-3 sm:grid-cols-[1fr_auto] sm:items-end"
          >
            <label className="grid gap-2 text-sm text-white/70">
              {m.api_demo_mutation_label()}
              <input
                value={value}
                onChange={(event) => setValue(event.target.value)}
                maxLength={256}
                required
                className="min-h-11 rounded-lg border border-white/15 bg-black/30 px-3 text-white outline-none focus:border-sky-300"
              />
            </label>
            <button
              type="submit"
              disabled={echo.isPending}
              className="min-h-11 rounded-full bg-sky-300 px-5 font-semibold text-zinc-950 disabled:opacity-50"
            >
              {m.api_demo_mutation_submit()}
            </button>
          </form>
          {echo.isError ? (
            <p role="alert" className="mt-4 text-rose-200">
              {m.api_demo_error()}
            </p>
          ) : null}
          {echo.data ? (
            <p
              className="mt-4 text-sm break-words text-emerald-200"
              aria-live="polite"
            >
              {m.api_demo_mutation_result()}: {echo.data.echo}
            </p>
          ) : null}
        </section>
        <p className="mt-8 text-xs text-white/35">{m.api_demo_noindex()}</p>
      </div>
    </main>
  );
}

function Capability({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-xl border border-white/10 bg-black/20 p-4">
      <dt className="text-xs text-white/45">{label}</dt>
      <dd className="mt-2 font-mono text-sm text-white">{value}</dd>
    </div>
  );
}
