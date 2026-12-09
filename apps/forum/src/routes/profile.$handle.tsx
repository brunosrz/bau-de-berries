import { createFileRoute } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import {
  getForumProfile,
  getForumSession,
  setForumRelationship,
} from '@baudeberries/api-client/graphql';
import { m } from '../paraglide/messages.js';

export const Route = createFileRoute('/profile/$handle')({
  component: ForumProfilePage,
});

function ForumProfilePage() {
  const { handle } = Route.useParams();
  const client = useQueryClient();
  const [relationship, setRelationship] = useState<'block' | 'mute' | null>(
    null,
  );
  const session = useQuery({
    queryKey: ['forum-session'],
    queryFn: getForumSession,
  });
  const profile = useQuery({
    queryKey: ['forum-profile', handle],
    queryFn: () => getForumProfile(handle),
  });
  const csrf = session.data?.csrfToken ?? '';
  const toggle = useMutation({
    mutationFn: ({
      target,
      kind,
      enabled,
    }: {
      target: string;
      kind: 'follow' | 'block' | 'mute';
      enabled: boolean;
    }) => setForumRelationship(target, kind, enabled, csrf),
    onSuccess: async () => {
      await client.invalidateQueries({ queryKey: ['forum-profile', handle] });
      setRelationship(null);
    },
  });

  if (profile.isPending)
    return (
      <main className="min-h-screen bg-[#09090b] p-8 text-white" role="status">
        {m.forum_loading()}
      </main>
    );
  if (profile.isError)
    return (
      <main
        className="min-h-screen bg-[#09090b] p-8 text-rose-200"
        role="alert"
      >
        {m.forum_load_error()}
      </main>
    );
  const { profile: account, posts } = profile.data;

  return (
    <main className="min-h-screen bg-[#09090b] px-5 py-10 text-white sm:px-10">
      <a className="text-sm text-sky-200 underline" href="/">
        {m.forum_nav_feed()}
      </a>
      <section className="mx-auto mt-8 max-w-3xl rounded-2xl border border-white/10 bg-white/[.025] p-6 sm:p-8">
        {account.avatarUrl ? (
          <img
            src={account.avatarUrl}
            alt=""
            className="mb-5 size-20 rounded-full border border-white/15 object-cover"
          />
        ) : (
          <div
            aria-hidden="true"
            className="mb-5 grid size-20 place-items-center rounded-full bg-sky-200/15 text-2xl font-semibold text-sky-100"
          >
            {account.displayName.trim().slice(0, 1).toLocaleUpperCase()}
          </div>
        )}
        <p className="font-mono text-xs tracking-widest text-sky-300">
          @{account.handle}
        </p>
        <h1 className="mt-2 text-3xl font-semibold">{account.displayName}</h1>
        <p className="mt-5 text-sm leading-7 text-white/70">
          {account.bio || m.forum_profile_bio()}
        </p>
        {account.location ? (
          <p className="mt-3 text-sm text-white/50">{account.location}</p>
        ) : null}
        {account.websiteUrl ? (
          <a
            className="mt-2 block text-sm text-sky-200 underline"
            href={account.websiteUrl}
            target="_blank"
            rel="noopener noreferrer"
          >
            {account.websiteUrl}
          </a>
        ) : null}
        <div className="mt-6 flex flex-wrap gap-5 text-sm text-white/65">
          <span>
            {account.postCount} {m.forum_profile_posts()}
          </span>
          <a href={`/profile/${encodeURIComponent(account.handle)}/followers`}>
            {account.followerCount} {m.forum_profile_followers()}
          </a>
          <a href={`/profile/${encodeURIComponent(account.handle)}/following`}>
            {account.followingCount} {m.forum_profile_following()}
          </a>
        </div>
        {session.data?.account && session.data.account.id !== account.id ? (
          <div className="mt-6 flex flex-wrap gap-3">
            <button
              type="button"
              onClick={() =>
                toggle.mutate({
                  target: account.id,
                  kind: 'follow',
                  enabled: !account.followedByViewer,
                })
              }
              disabled={toggle.isPending}
              className="rounded-full bg-white px-4 py-2 text-sm font-medium text-zinc-950"
            >
              {account.followedByViewer ? m.forum_unfollow() : m.forum_follow()}
            </button>
            <button
              type="button"
              onClick={() =>
                setRelationship(relationship === 'block' ? null : 'block')
              }
              className="rounded-full border border-white/15 px-4 py-2 text-sm text-white/70"
            >
              {m.forum_block()}
            </button>
            <button
              type="button"
              onClick={() =>
                setRelationship(relationship === 'mute' ? null : 'mute')
              }
              className="rounded-full border border-white/15 px-4 py-2 text-sm text-white/70"
            >
              {m.forum_mute()}
            </button>
            {relationship ? (
              <button
                type="button"
                onClick={() =>
                  toggle.mutate({
                    target: account.id,
                    kind: relationship,
                    enabled: true,
                  })
                }
                disabled={toggle.isPending}
                className="rounded-full border border-rose-200/30 px-4 py-2 text-sm text-rose-100"
              >
                {relationship === 'block' ? m.forum_block() : m.forum_mute()}
              </button>
            ) : null}
          </div>
        ) : null}
      </section>
      <section className="mx-auto mt-8 max-w-3xl space-y-4">
        <h2 className="text-xl font-semibold">{m.forum_profile_posts()}</h2>
        {posts.nodes.map((post) => (
          <article
            key={post.id}
            className="rounded-2xl border border-white/10 bg-white/[.025] p-6"
          >
            <h3 className="text-lg font-semibold">{post.title}</h3>
            <p className="mt-3 text-sm leading-7 whitespace-pre-wrap text-white/65">
              {post.bodyMarkdown}
            </p>
          </article>
        ))}
      </section>
    </main>
  );
}
