import { createFileRoute, redirect } from '@tanstack/react-router';

const forumAppUrl = 'https://social.baudeberries.com/';

export const Route = createFileRoute('/forum')({
  beforeLoad: ({ location }) => {
    throw redirect({
      href: `${forumAppUrl}${location.searchStr}${location.hash}`,
    });
  },
});
