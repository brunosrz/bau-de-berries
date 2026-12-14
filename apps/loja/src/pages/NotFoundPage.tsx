import { m } from "../paraglide/messages";
import { Link } from "../router/compat.tsx";
import { useAuth } from "../hooks/useAuth";

export default function NotFoundPage() {
  const { isAuthenticated, isAdmin } = useAuth();
  const homePath = isAuthenticated ? (isAdmin ? "/admin" : "/") : "/";

  return (
    <div className="not-found-page page-enter">
      <span className="not-found-code">404</span>
      <h1 className="not-found-title">{m.store_not_found_title()}</h1>
      <p className="not-found-text">{m.store_not_found_description()}</p>
      <Link to={homePath} className="btn-primary">
        {m.store_go_store()}
      </Link>
    </div>
  );
}
