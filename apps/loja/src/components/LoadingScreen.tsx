import { m } from "../paraglide/messages";

export default function LoadingScreen({ label = m.store_loading() }: { label?: string }) {
  return (
    <div className="loading-screen" role="status">
      {label}
      <span className="loading-dots" aria-hidden="true">
        <span />
        <span />
        <span />
      </span>
    </div>
  );
}
