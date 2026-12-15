import {
  createStartHandler,
  defaultStreamHandler,
  createServerEntry as createCoreServerEntry,
} from '@tanstack/react-start/server';
import type { Register } from '@tanstack/react-router';
import type { RequestHandler } from '@tanstack/react-start/server';
import { paraglideMiddleware } from './paraglide/server';

const fetchStart = createStartHandler(defaultStreamHandler);

type ServerEntry = { fetch: RequestHandler<Register> };
export const createServerEntry: (entry: ServerEntry) => ServerEntry =
  createCoreServerEntry<Register>;
export default createServerEntry({
  fetch: (request) => paraglideMiddleware(request, () => fetchStart(request)),
});
