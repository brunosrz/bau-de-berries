/**
 * Shared list response used by the storefront service layer.
 *
 * This is the UI contract expected from the future Rust commerce API.
 */
export interface Page<T> {
  content: T[];
  /** Zero-based page index. */
  page: number;
  size: number;
  totalElements: number;
  totalPages: number;
}

/**
 * Standard storefront paging and sort parameters.
 */
export interface PageParams {
  page?: number;
  size?: number;
  sort?: string;
}

/** Default page size used by storefront lists. */
export const DEFAULT_PAGE_SIZE = 20;

export function emptyPage<T>(size: number = DEFAULT_PAGE_SIZE): Page<T> {
  return { content: [], page: 0, size, totalElements: 0, totalPages: 0 };
}

/**
 * Coerce a response body into a Page<T>.
 *
 * Two things it defends against, both of which used to be render-time crashes:
 * a missing/null `content` (`.map` of undefined), and a bare array — which is
 * what an older backend build, or any endpoint that hasn't been paginated yet,
 * still returns. Treating an array as a single full page means a stale server
 * degrades to the old behaviour instead of blanking the screen.
 */
export function toPage<T>(data: unknown, requested: PageParams = {}): Page<T> {
  if (Array.isArray(data)) {
    return {
      content: data as T[],
      page: 0,
      size: data.length,
      totalElements: data.length,
      totalPages: data.length > 0 ? 1 : 0,
    };
  }

  const body = (data ?? {}) as Partial<Page<T>>;
  const content = Array.isArray(body.content) ? body.content : [];
  const size = body.size ?? requested.size ?? DEFAULT_PAGE_SIZE;
  const totalElements = body.totalElements ?? content.length;

  return {
    content,
    page: body.page ?? requested.page ?? 0,
    size,
    totalElements,
    totalPages: body.totalPages ?? (size > 0 ? Math.ceil(totalElements / size) : 0),
  };
}
