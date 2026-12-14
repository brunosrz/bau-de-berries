/** Routes that render the catalogue search box. */
export const SEARCHABLE_ROUTES = ["/", "/browse", "/games/:id"];

export function isSearchableRoute(pathname: string): boolean {
  return SEARCHABLE_ROUTES.some((pattern) => {
    if (pattern === "/") return pathname === "/";
    const prefix = pattern.split("/:")[0];
    return pathname === prefix || pathname.startsWith(`${prefix}/`);
  });
}
