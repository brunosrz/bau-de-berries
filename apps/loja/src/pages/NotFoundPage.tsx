import { Link } from "../router/compat.tsx";
import { useAuth } from "../hooks/useAuth";

export default function NotFoundPage() {
  const { isAuthenticated, isAdmin } = useAuth();
  const homePath = isAuthenticated ? (isAdmin ? "/admin" : "/") : "/";

  return (
    <div className="not-found-page page-enter">
      <span className="not-found-code">404</span>
      <h1 className="not-found-title">Página não encontrada</h1>
      <p className="not-found-text">Este endereço não existe ou foi movido.</p>
      <Link to={homePath} className="btn-primary">
        {isAuthenticated ? "Voltar à loja" : "Ir à loja"}
      </Link>
    </div>
  );
}
