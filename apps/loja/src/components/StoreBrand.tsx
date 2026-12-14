import { m } from "../paraglide/messages";
import { Link } from "../router/compat.tsx";

export default function StoreBrand() {
  return (
    <Link to="/" className="sidebar-brand" aria-label={m.site_name()}>
      <img
        src="/brand/favicon-options/favicon-option-3-128.png"
        className="sidebar-brand-logo"
        alt=""
        aria-hidden="true"
      />
      <span className="sidebar-brand-name">{m.site_name()}</span>
    </Link>
  );
}
