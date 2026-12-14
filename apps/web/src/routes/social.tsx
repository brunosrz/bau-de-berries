import { createFileRoute, redirect } from '@tanstack/react-router';

const socialAppUrl = 'https://social.baudeberries.com/';

export const Route = createFileRoute('/social')({
  beforeLoad: ({ location }) => {
    throw redirect({
      href: `${socialAppUrl}${location.searchStr}${location.hash}`,
    });
  },
});
