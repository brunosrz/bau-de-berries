import { useEffect } from "react";
import { m } from "../../paraglide/messages.js";
import { accountAppUrl, currentStoreReturnTarget } from "../../lib/account";
import { useLocation } from "../../router/compat";

export default function RegisterPage() {
  const returnTo = useLocation().search.get("returnTo") || currentStoreReturnTarget();
  const accountUrl = accountAppUrl("/register", returnTo);
  useEffect(() => window.location.assign(accountUrl), [accountUrl]);
  return (
    <main className="auth-page" role="status">
      <h1>{m.account_redirect_title()}</h1>
      <p>{m.account_redirect_description()}</p>
      <a className="btn-primary" href={accountUrl}>
        {m.account_redirect_open()}
      </a>
    </main>
  );
}
