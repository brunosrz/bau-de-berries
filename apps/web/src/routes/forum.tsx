import { createFileRoute, redirect } from '@tanstack/react-router';

const socialAppUrl = 'https://social.baudeberries.com/';

/** Keep the previous site URL as an alias for links already shared publicly. */
export const Route = createFileRoute('/forum')({
  beforeLoad: ({ location }) => {
    throw redirect({
      href: `${socialAppUrl}${location.searchStr}${location.hash}`,
    });
  },
});
