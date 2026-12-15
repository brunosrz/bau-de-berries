import {
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import {
  getSocialProfileConnections,
  getAccountSession,
  setSocialRelationship,
} from '@baudeberries/api-client/graphql';
import { m } from '../paraglide/messages.js';

export function SocialConnections({
  handle,
  section,
}: {
  handle: string;
  section: 'followers' | 'following';
}) {
  const client = useQueryClient();
  const session = useQuery({
    queryKey: ['account-session'],
    queryFn: getAccountSession,
  });
  const connections = useInfiniteQuery({
    queryKey: ['social-profile-connections', handle, section],
    queryFn: ({ pageParam }) =>
      getSocialProfileConnections(handle, section, 20, pageParam),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (page) =>
      page.pageInfo.hasNextPage
        ? (page.pageInfo.endCursor ?? undefined)
        : undefined,
  });
  const follow = useMutation({
    mutationFn: ({
      accountId,
      enabled,
    }: {
      accountId: string;
      enabled: boolean;
    }) =>
      setSocialRelationship(
        accountId,
        'follow',
        enabled,
        session.data?.csrfToken ?? '',
      ),
    onSuccess: async () => {
      await client.invalidateQueries({
        queryKey: ['social-profile-connections', handle],
      });
      await client.invalidateQueries({ queryKey: ['social-profile', handle] });
    },
  });
  const label =
    section === 'followers'
      ? m.social_profile_followers()
      : m.social_profile_following();

  return (
    <main className="min-h-screen bg-[#09090b] px-5 py-10 text-white sm:px-10">
      <a
        className="text-sm text-sky-200 underline"
        href={`/profile/${encodeURIComponent(handle)}`}
      >
        {m.social_nav_profile()}
      </a>
      <section className="mx-auto mt-8 max-w-3xl rounded-2xl border border-white/10 bg-white/[.025] p-6 sm:p-8">
        <h1 className="text-2xl font-semibold">{label}</h1>
        {connections.isPending ? (
          <p role="status" className="mt-5 text-white/60">
            {m.social_loading()}
          </p>
        ) : null}
        {connections.isError ? (
          <p role="alert" className="mt-5 text-rose-200">
            {m.social_load_error()}
          </p>
        ) : null}
        <ul className="mt-5 divide-y divide-white/10">
          {connections.data?.pages
            .flatMap((page) => page.nodes)
            .map((person) => (
              <li
                key={person.id}
                className="flex items-center justify-between gap-3 py-4"
              >
                <a
                  className="min-w-0"
                  href={`/profile/${encodeURIComponent(person.handle)}`}
                >
                  <span className="block truncate font-medium">
                    {person.displayName}
                  </span>
                  <span className="mt-1 block text-sm text-white/55">
                    @{person.handle}
                  </span>
                </a>
                {session.data?.account &&
                session.data.account.id !== person.id ? (
                  <button
                    type="button"
                    disabled={follow.isPending}
                    onClick={() =>
                      follow.mutate({
                        accountId: person.id,
                        enabled: !person.followedByViewer,
                      })
                    }
                    className="shrink-0 rounded-full border border-white/15 px-4 py-2 text-sm"
                  >
                    {person.followedByViewer
                      ? m.social_unfollow()
                      : m.social_follow()}
                  </button>
                ) : null}
              </li>
            ))}
        </ul>
        {!connections.isPending &&
        connections.data?.pages.every((page) => page.nodes.length === 0) ? (
          <p className="mt-5 text-sm text-white/55">
            {m.social_connections_empty()}
          </p>
        ) : null}
        {connections.hasNextPage ? (
          <button
            type="button"
            onClick={() => void connections.fetchNextPage()}
            disabled={connections.isFetchingNextPage}
            className="mt-5 rounded-full border border-white/20 px-4 py-2 text-sm"
          >
            {connections.isFetchingNextPage
              ? m.social_loading()
              : m.social_load_more()}
          </button>
        ) : null}
      </section>
    </main>
  );
}
