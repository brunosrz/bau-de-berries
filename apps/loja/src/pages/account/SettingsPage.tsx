import { m } from "../../paraglide/messages.js";
import { accountAppUrl, currentStoreReturnTarget } from "../../lib/account";

export default function SettingsPage() {
  const accountUrl = accountAppUrl("/dashboard", currentStoreReturnTarget());
  return (
    <section className="settings-page">
      <p className="eyebrow">Baú de Berries</p>
      <h1 className="page-title">{m.account_redirect_title()}</h1>
      <p className="page-subtitle">{m.account_redirect_description()}</p>
      <a className="btn-primary" href={accountUrl}>
        {m.account_redirect_open()}
      </a>
    </section>
  );
}
