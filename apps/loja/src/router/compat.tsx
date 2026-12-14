import { useCallback, useEffect } from "react";
import type { AnchorHTMLAttributes, ReactNode } from "react";
import { Outlet, useNavigate as useTanStackNavigate, useRouterState } from "@tanstack/react-router";

export { Outlet };

type NavigateOptions = { replace?: boolean; state?: unknown };

export function useNavigate() {
  const navigate = useTanStackNavigate();
  return useCallback(
    (to: string | number, options: NavigateOptions = {}) => {
      if (typeof to === "number") {
        window.history.go(to);
        return;
      }
      const url = new URL(to, window.location.origin);
      void navigate({
        to: url.pathname as never,
        search: Object.fromEntries(url.searchParams) as never,
        hash: url.hash.slice(1),
        replace: options.replace,
        state: options.state as never,
      });
    },
    [navigate]
  );
}

export function useLocation() {
  const location = useRouterState({ select: (state) => state.location });
  return {
    pathname: location.pathname,
    search: new URLSearchParams(location.searchStr),
    hash: location.hash,
    state: location.state,
  };
}

export function useParams<T extends Record<string, string | undefined>>() {
  return useRouterState({ select: (state) => state.matches.at(-1)?.params }) as unknown as T;
}

export function useSearchParams(): [
  URLSearchParams,
  (next: URLSearchParams | Record<string, string>, options?: { replace?: boolean }) => void,
] {
  const location = useRouterState({ select: (state) => state.location });
  const navigate = useTanStackNavigate();
  const params = new URLSearchParams(location.searchStr);
  const setParams = (
    next: URLSearchParams | Record<string, string>,
    options: { replace?: boolean } = {}
  ) => {
    const values = next instanceof URLSearchParams ? Object.fromEntries(next.entries()) : next;
    void navigate({
      to: location.pathname as never,
      search: values as never,
      replace: options.replace,
    });
  };
  return [params, setParams];
}

type LinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, "href"> & {
  to: string;
  replace?: boolean;
  children?: ReactNode;
};

export function Link({ to, replace, onClick, children, ...props }: LinkProps) {
  const navigate = useNavigate();
  return (
    <a
      {...props}
      href={to}
      onClick={(event) => {
        onClick?.(event);
        if (
          event.defaultPrevented ||
          event.button !== 0 ||
          event.metaKey ||
          event.ctrlKey ||
          event.shiftKey ||
          event.altKey ||
          props.target === "_blank"
        ) {
          return;
        }
        event.preventDefault();
        navigate(to, { replace });
      }}
    >
      {children}
    </a>
  );
}

type NavLinkProps = LinkProps & { end?: boolean };

export function NavLink({ to, end = false, className, ...props }: NavLinkProps) {
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const active = end ? pathname === to : pathname === to || pathname.startsWith(`${to}/`);
  return (
    <Link
      {...props}
      to={to}
      aria-current={active ? "page" : undefined}
      className={`${className ?? ""} ${active ? "active" : ""}`.trim()}
    />
  );
}

export function Navigate({ to, replace = false }: { to: string; replace?: boolean }) {
  const navigate = useNavigate();
  useEffect(() => navigate(to, { replace }), [navigate, replace, to]);
  return null;
}
