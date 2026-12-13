import { useState } from "react";
import { CircleAlert } from "lucide-react";
import { m } from "../paraglide/messages";

export default function AuthSessionProblem({ onRetry }: { onRetry: () => Promise<void> }) {
  const [isRetrying, setIsRetrying] = useState(false);

  async function retry() {
    setIsRetrying(true);
    try {
      await onRetry();
    } catch {
      // AuthContext keeps the unavailable state; the message remains visible.
    } finally {
      setIsRetrying(false);
    }
  }

  return (
    <section className="alert alert-error session-problem" role="alert">
      <CircleAlert aria-hidden="true" />
      <p>{m.store_session_problem()}</p>
      <button
        className="btn-outline btn-sm"
        type="button"
        onClick={() => void retry()}
        disabled={isRetrying}
      >
        {isRetrying ? m.store_loading() : m.store_session_retry()}
      </button>
    </section>
  );
}
