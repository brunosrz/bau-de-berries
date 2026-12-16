import { createFileRoute, redirect } from '@tanstack/react-router';

import { getSocialAppOrigin } from '../lib/app-origins.js';

/** Keep the previous site URL as an alias for links already shared publicly. */
export const Route = createFileRoute('/forum')({
  beforeLoad: ({ location }) => {
    throw redirect({
      href: `${getSocialAppOrigin()}/${location.searchStr}${location.hash}`,
    });
  },
});
