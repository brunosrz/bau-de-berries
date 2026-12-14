import { m } from "../../paraglide/messages";
import { Link } from "../../router/compat.tsx";
import { useAuth } from "../../hooks/useAuth";
import { displayNameOf } from "../../types/user";
import AvatarMark from "../../components/account/AvatarMark";

export default function ProfilePage() {
  const { currentUser, userRole } = useAuth();

  // ProtectedRoute has already established there's a session; this covers the
  // frame where /users/me is still in flight.
  if (!currentUser) {
    return <div className="loading-screen">{m.store_loading_profile()}</div>;
  }

  const name = displayNameOf(currentUser);
  return (
    <div className="account-page">
      <h2 className="page-title">{m.store_profile_title()}</h2>

      <section className="profile-header">
        {currentUser.avatarUrl ? (
          <img className="profile-avatar" src={currentUser.avatarUrl} alt="" />
        ) : (
          <AvatarMark
            avatarKey={currentUser.avatarKey}
            name={name}
            size="88px"
            className="profile-avatar"
          />
        )}

        <div className="profile-identity">
          <h3 className="profile-name">{name}</h3>

          <div className="profile-meta">
            {userRole && <span className={`role-badge ${userRole.toLowerCase()}`}>{userRole}</span>}
          </div>
        </div>

        <Link to="/settings" className="btn-outline profile-edit">
          Edit profile
        </Link>
      </section>

      <section className="profile-section">
        <h3 className="profile-section-title">{m.store_library_section()}</h3>
        <p className="profile-empty">{m.store_library_available()}</p>
        <Link to="/library" className="accent">
          Abrir biblioteca
        </Link>
      </section>
    </div>
  );
}
