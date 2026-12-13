import { m } from "../paraglide/messages";
import * as DropdownMenu from "@radix-ui/react-dropdown-menu";
import { CircleAlert, UserRound } from "lucide-react";
import { useNavigate } from "../router/compat";
import { useAuth } from "../hooks/useAuth";
import { accountAppUrl, currentStoreReturnTarget } from "../lib/account";
import { displayNameOf } from "../types/user";
import AvatarMark from "./account/AvatarMark";

export default function UserAvatar() {
  const {
    currentUser,
    isAuthenticated,
    isAdmin,
    isSessionUnavailable,
    logout,
    refreshCurrentUser,
  } = useAuth();
  const navigate = useNavigate();
  const displayName = currentUser ? displayNameOf(currentUser) : "";

  function openLogin() {
    navigate(`/login?returnTo=${encodeURIComponent(currentStoreReturnTarget())}`);
  }

  if (isSessionUnavailable) {
    return (
      <button
        className="user-avatar user-avatar-session-error"
        type="button"
        onClick={() => void refreshCurrentUser().catch(() => {})}
        aria-label={m.store_session_retry()}
        title={m.store_session_problem()}
      >
        <CircleAlert aria-hidden="true" />
      </button>
    );
  }

  async function signOut() {
    try {
      await logout();
      navigate("/");
    } catch {
      // Keep the session visible if the server did not clear its shared cookie.
    }
  }

  if (!isAuthenticated || !currentUser) {
    return (
      <button
        className="user-avatar user-avatar-guest"
        type="button"
        onClick={openLogin}
        aria-label={m.store_sign_in_account()}
        title={m.store_sign_in()}
      >
        <UserRound aria-hidden="true" />
      </button>
    );
  }

  return (
    <DropdownMenu.Root>
      <DropdownMenu.Trigger asChild>
        <button
          className="user-avatar"
          id="userAvatar"
          type="button"
          aria-label={m.store_account_menu({ name: displayName })}
          title={displayName}
        >
          {currentUser.avatarUrl ? (
            <img src={currentUser.avatarUrl} alt="" />
          ) : (
            <AvatarMark avatarKey={currentUser.avatarKey} name={displayName} size="100%" />
          )}
        </button>
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content className="avatar-menu" align="end" sideOffset={8}>
          <div className="avatar-menu-identity">
            <span className="avatar-menu-name">{displayName}</span>
            {isAdmin ? <span className="role-badge admin">{m.store_site_admin()}</span> : null}
          </div>
          <DropdownMenu.Separator className="avatar-menu-separator" />
          <DropdownMenu.Item className="avatar-menu-item" onSelect={() => navigate("/profile")}>
            {m.store_dashboard()}
          </DropdownMenu.Item>
          <DropdownMenu.Item
            className="avatar-menu-item"
            onSelect={() =>
              window.location.assign(accountAppUrl("/dashboard", currentStoreReturnTarget()))
            }
          >
            {m.store_account_settings()}
          </DropdownMenu.Item>
          {isAdmin ? (
            <DropdownMenu.Item className="avatar-menu-item" onSelect={() => navigate("/admin")}>
              {m.store_administration()}
            </DropdownMenu.Item>
          ) : null}
          <DropdownMenu.Separator className="avatar-menu-separator" />
          <DropdownMenu.Item className="avatar-menu-item" onSelect={() => void signOut()}>
            {m.store_sign_out()}
          </DropdownMenu.Item>
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}
