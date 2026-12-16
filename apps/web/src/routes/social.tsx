import { createFileRoute, redirect } from '@tanstack/react-router';

import { getSocialAppOrigin } from '../lib/app-origins.js';

export const Route = createFileRoute('/social')({
  beforeLoad: ({ location }) => {
    throw redirect({
      href: `${getSocialAppOrigin()}/${location.searchStr}${location.hash}`,
    });
  },
});
