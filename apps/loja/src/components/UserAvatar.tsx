import * as DropdownMenu from "@radix-ui/react-dropdown-menu";
import { useNavigate } from "../router/compat";
import { useAuth } from "../hooks/useAuth";
import { accountAppUrl, currentStoreReturnTarget } from "../lib/account";
import { displayNameOf } from "../types/user";
import AvatarMark from "./account/AvatarMark";

export default function UserAvatar() {
  const { currentUser, isAuthenticated, isAdmin, logout } = useAuth();
  const navigate = useNavigate();
  const displayName = currentUser ? displayNameOf(currentUser) : "";

  function openLogin() {
    navigate(`/login?returnTo=${encodeURIComponent(currentStoreReturnTarget())}`);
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
        className="user-avatar"
        type="button"
        onClick={openLogin}
        aria-label="Sign in to your Baú de Berries account"
        title="Sign in"
      >
        <AvatarMark avatarKey={null} name="Baú" size="100%" />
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
          aria-label={`Account menu for ${displayName}`}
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
            {isAdmin ? <span className="role-badge admin">Site administrator</span> : null}
          </div>
          <DropdownMenu.Separator className="avatar-menu-separator" />
          <DropdownMenu.Item className="avatar-menu-item" onSelect={() => navigate("/profile")}>
            Store dashboard
          </DropdownMenu.Item>
          <DropdownMenu.Item
            className="avatar-menu-item"
            onSelect={() =>
              window.location.assign(accountAppUrl("/dashboard", currentStoreReturnTarget()))
            }
          >
            Account settings
          </DropdownMenu.Item>
          {isAdmin ? (
            <DropdownMenu.Item className="avatar-menu-item" onSelect={() => navigate("/admin")}>
              Administration
            </DropdownMenu.Item>
          ) : null}
          <DropdownMenu.Separator className="avatar-menu-separator" />
          <DropdownMenu.Item className="avatar-menu-item" onSelect={() => void signOut()}>
            Sign out
          </DropdownMenu.Item>
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}
