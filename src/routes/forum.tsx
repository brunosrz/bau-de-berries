import { createFileRoute } from '@tanstack/react-router';
import { useInfiniteQuery } from '@tanstack/react-query';
import ReactMarkdown from 'react-markdown';
import rehypeSanitize from 'rehype-sanitize';
import remarkGfm from 'remark-gfm';
import { SiteHeader } from '../components/SiteHeader.js';
import { createSeoHead } from '../lib/seo.js';
import { getForumPosts } from '../lib/graphql/operations.js';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';

export const Route = createFileRoute('/forum')({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';

    return createSeoHead({
      locale,
      title: m.page_forum_title(),
      description: m.page_forum_desc(),
      canonicalPath: isEnglish ? '/en/forum' : '/forum',
      portuguesePath: '/forum',
      englishPath: '/en/forum',
      imageAlt: m.page_forum_image_alt(),
      imagePath: `/social-card-forum-${locale}.png`,
      breadcrumbs: [
        { name: m.nav_home(), path: isEnglish ? '/en' : '/' },
        {
          name: m.nav_forum(),
          path: isEnglish ? '/en/forum' : '/forum',
        },
      ],
    });
  },
  component: ForumPage,
});

function ForumPage() {
  const isEnglish = getLocale() === 'en';
  const posts = useInfiniteQuery({
    queryKey: ['forum-posts'],
    queryFn: ({ pageParam }) => getForumPosts({ first: 5, after: pageParam }),
    initialPageParam: null as string | null,
    getNextPageParam: (lastPage) =>
      lastPage.pageInfo.hasNextPage ? lastPage.pageInfo.endCursor : undefined,
  });

  return (
    <main className="min-h-screen bg-[#09090b] text-white">
      <SiteHeader activePath="/forum" />
      <section className="mx-auto max-w-5xl px-5 py-12 sm:px-8 sm:py-16">
        <p className="font-mono text-[10px] tracking-[.28em] text-sky-300 uppercase">
          {m.page_forum_kicker()}
        </p>
        <h1 className="font-display mt-4 text-4xl font-semibold tracking-tight sm:text-5xl">
          {m.page_forum_hero_title()}
        </h1>
        <p className="mt-4 max-w-3xl text-base leading-7 text-white/65">
          {m.page_forum_hero_copy()}
        </p>

        <div className="mt-8 flex flex-wrap items-center gap-3">
          <a
            href="mailto:bruno.soarxz@gmail.com?subject=Projeto%20para%20o%20f%C3%B3rum"
            className="rounded-full bg-white px-5 py-3 text-sm font-semibold text-zinc-950 transition hover:bg-sky-100"
          >
            {m.forum_submit_project()}
          </a>
          <a
            href={isEnglish ? '/en/privacy' : '/privacy'}
            className="rounded-full border border-white/15 px-5 py-3 text-sm text-white/75 transition hover:border-white/30 hover:text-white"
          >
            {m.privacy_page_title()}
          </a>
        </div>

        {posts.isPending ? (
          <p className="mt-12 text-sm text-white/55" role="status">
            {m.forum_loading()}
          </p>
        ) : posts.isError ? (
          <div className="mt-12 rounded-2xl border border-rose-300/20 bg-rose-300/5 p-5">
            <p className="text-sm text-rose-100">{m.forum_load_error()}</p>
            <button
              type="button"
              onClick={() => void posts.refetch()}
              className="mt-3 text-sm text-sky-200 underline underline-offset-4"
            >
              {m.forum_retry()}
            </button>
          </div>
        ) : (
          <>
            <div className="mt-12 space-y-5">
              {posts.data.pages.flatMap((page) => page.nodes).length === 0 ? (
                <p className="rounded-2xl border border-white/10 bg-white/[.025] p-6 text-sm text-white/60">
                  {m.forum_empty()}
                </p>
              ) : (
                posts.data.pages
                  .flatMap((page) => page.nodes)
                  .map((post) => (
                    <article
                      key={post.id}
                      className="rounded-2xl border border-white/10 bg-white/[.025] p-6 sm:p-8"
                    >
                      <div className="flex flex-wrap items-start justify-between gap-3">
                        <div className="flex items-start gap-3">
                          {post.authorAvatarUrl ? (
                            <img
                              src={post.authorAvatarUrl}
                              alt=""
                              loading="lazy"
                              referrerPolicy="no-referrer"
                              className="size-10 rounded-full border border-white/10 object-cover"
                            />
                          ) : (
                            <span
                              aria-hidden="true"
                              className="grid size-10 place-items-center rounded-full bg-sky-300/10 text-sm font-semibold text-sky-100"
                            >
                              {post.authorDisplayName.slice(0, 1).toUpperCase()}
                            </span>
                          )}
                          <div>
                            <h2 className="font-display text-xl font-semibold text-white sm:text-2xl">
                              {post.title}
                            </h2>
                            <p className="mt-2 text-xs text-white/45">
                              {post.authorDisplayName} ·{' '}
                              {new Intl.DateTimeFormat(
                                isEnglish ? 'en' : 'pt-BR',
                                {
                                  dateStyle: 'medium',
                                },
                              ).format(
                                new Date(
                                  `${post.publishedAt.replace(' ', 'T')}Z`,
                                ),
                              )}
                            </p>
                          </div>
                        </div>
                        <div className="flex gap-4">
                          {post.projectUrl ? (
                            <a
                              href={post.projectUrl}
                              target="_blank"
                              rel="noreferrer"
                              className="text-sm text-sky-200 underline underline-offset-4"
                            >
                              {m.forum_view_project()}
                            </a>
                          ) : null}
                          <a
                            href={`mailto:bruno.soarxz@gmail.com?subject=${encodeURIComponent(`Denúncia de publicação: ${post.title}`)}&body=${encodeURIComponent(`Publicação: ${post.id}\nMotivo da denúncia: `)}`}
                            className="text-sm text-white/50 underline underline-offset-4 hover:text-white"
                          >
                            {m.forum_report_post()}
                          </a>
                        </div>
                      </div>
                      <div className="forum-prose mt-6">
                        <ReactMarkdown
                          remarkPlugins={[remarkGfm]}
                          rehypePlugins={[rehypeSanitize]}
                          components={{
                            h1: ({ children }) => (
                              <h3 className="mt-6 text-xl font-semibold text-white">
                                {children}
                              </h3>
                            ),
                            h2: ({ children }) => (
                              <h3 className="mt-5 text-lg font-semibold text-white">
                                {children}
                              </h3>
                            ),
                            p: ({ children }) => (
                              <p className="mt-3 text-sm leading-7 text-white/70">
                                {children}
                              </p>
                            ),
                            ul: ({ children }) => (
                              <ul className="mt-3 list-disc space-y-1 pl-5 text-sm leading-7 text-white/70">
                                {children}
                              </ul>
                            ),
                            ol: ({ children }) => (
                              <ol className="mt-3 list-decimal space-y-1 pl-5 text-sm leading-7 text-white/70">
                                {children}
                              </ol>
                            ),
                            a: ({ href, children }) => (
                              <a
                                href={href}
                                target="_blank"
                                rel="noreferrer"
                                className="text-sky-200 underline underline-offset-4"
                              >
                                {children}
                              </a>
                            ),
                            code: ({ children }) => (
                              <code className="rounded bg-black/30 px-1.5 py-0.5 text-sky-100">
                                {children}
                              </code>
                            ),
                            blockquote: ({ children }) => (
                              <blockquote className="mt-4 border-l-2 border-sky-200/40 pl-4 text-white/55">
                                {children}
                              </blockquote>
                            ),
                          }}
                        >
                          {post.bodyMarkdown}
                        </ReactMarkdown>
                      </div>
                    </article>
                  ))
              )}
            </div>
            {posts.hasNextPage ? (
              <button
                type="button"
                onClick={() => void posts.fetchNextPage()}
                disabled={posts.isFetchingNextPage}
                className="mt-7 rounded-full border border-white/15 px-5 py-3 text-sm text-white transition hover:border-sky-200/50 disabled:opacity-50"
              >
                {posts.isFetchingNextPage
                  ? m.forum_loading()
                  : m.forum_load_more()}
              </button>
            ) : null}
          </>
        )}
      </section>
    </main>
  );
}
