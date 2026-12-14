import { useLocation } from "../../router/compat.tsx";
import type { ReactNode } from "react";

// Re-keying on the path remounts the wrapper, which replays the CSS enter
// animation on every route change without any timers.
export default function PageTransition({ children }: { children?: ReactNode }) {
  const { pathname } = useLocation();

  return (
    <div className="page-enter" key={pathname}>
      {children}
    </div>
  );
}
