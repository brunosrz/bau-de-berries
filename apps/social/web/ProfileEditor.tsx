import { useEffect, useRef, useState } from 'react';
import { Link2, Plus } from 'lucide-react';
import { m } from '../src/paraglide/messages';
import { graphql, updateProfileMutation, type Profile } from './api';

type ProfileFields = {
  displayName: string;
  bio: string;
  location: string;
  websiteUrl: string;
};

function fieldsFromProfile(profile: Profile): ProfileFields {
  return {
    displayName: profile.displayName,
    bio: profile.bio,
    location: profile.location,
    websiteUrl: profile.websiteUrl ?? '',
  };
}

// The original editor opens as a dialog with cancel/save in its header,
// a cover and overlapping avatar, followed by the profile fields.
export function ProfileEditor({
  profile,
  csrf,
  onSaved,
}: {
  profile: Profile;
  csrf: string;
  onSaved: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [open, setOpen] = useState(false);
  const [fields, setFields] = useState(() => fieldsFromProfile(profile));
  const [linkOpen, setLinkOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState(false);
  const [saved, setSaved] = useState(false);
  const initial = useRef(fields);

  useEffect(() => {
    if (open) dialog.current?.showModal();
  }, [open]);

  function show() {
    const next = fieldsFromProfile(profile);
    initial.current = next;
    setFields(next);
    setLinkOpen(Boolean(next.websiteUrl));
    setError(false);
    setSaved(false);
    setOpen(true);
  }

  function close() {
    if (saving) return;
    const dirty = JSON.stringify(fields) !== JSON.stringify(initial.current);
    if (dirty && !window.confirm(m.social_discard_profile_changes())) return;
    dialog.current?.close();
    setOpen(false);
  }

  function change(key: keyof ProfileFields, value: string) {
    setFields((current) => ({ ...current, [key]: value }));
  }

  return (
    <>
      <button className="primary" onClick={show}>
        {m.social_edit_profile()}
      </button>
      {saved && <p role="status">{m.social_profile_saved()}</p>}
      {open && (
        <dialog
          ref={dialog}
          className="profile-dialog"
          aria-labelledby="profile-dialog-title"
          onCancel={(event) => {
            event.preventDefault();
            close();
          }}
          onClick={(event) => {
            if (event.target === event.currentTarget) close();
          }}
        >
          <form
            onSubmit={async (event) => {
              event.preventDefault();
              if (saving) return;
              setSaving(true);
              setError(false);
              try {
                await graphql(updateProfileMutation, { input: fields }, csrf);
                dialog.current?.close();
                setOpen(false);
                setSaved(true);
                onSaved();
              } catch {
                setError(true);
              } finally {
                setSaving(false);
              }
            }}
          >
            <header className="profile-dialog-header">
              <button type="button" onClick={close} disabled={saving}>
                {m.social_cancel()}
              </button>
              <h2 id="profile-dialog-title">{m.social_edit_profile()}</h2>
              <button className="primary" disabled={saving}>
                {m.social_save_changes()}
              </button>
            </header>
            <div className="profile-dialog-cover">
              {profile.avatarUrl ? (
                <img
                  className="profile-dialog-avatar"
                  src={profile.avatarUrl}
                  alt=""
                />
              ) : (
                <span
                  className="profile-dialog-avatar avatar"
                  aria-hidden="true"
                >
                  {profile.displayName.charAt(0).toLocaleUpperCase()}
                </span>
              )}
            </div>
            <div className="profile-dialog-fields">
              <label>
                {m.social_display_name_label()}
                <input
                  value={fields.displayName}
                  onChange={(event) =>
                    change('displayName', event.target.value)
                  }
                  maxLength={80}
                  required
                />
              </label>
              <label>
                {m.social_profile_bio()}
                <textarea
                  value={fields.bio}
                  onChange={(event) => change('bio', event.target.value)}
                  maxLength={500}
                  rows={4}
                />
              </label>
              <label>
                {m.social_location()}
                <input
                  value={fields.location}
                  onChange={(event) => change('location', event.target.value)}
                  maxLength={120}
                />
              </label>
              {linkOpen ? (
                <label>
                  {m.social_website()}
                  <input
                    type="url"
                    value={fields.websiteUrl}
                    onChange={(event) =>
                      change('websiteUrl', event.target.value)
                    }
                  />
                </label>
              ) : (
                <button
                  className="profile-link-pill"
                  type="button"
                  onClick={() => setLinkOpen(true)}
                >
                  <Plus size={16} aria-hidden="true" /> {m.social_website()}
                </button>
              )}
              {linkOpen && fields.websiteUrl && (
                <span className="profile-link-indicator">
                  <Link2 size={16} aria-hidden="true" />
                </span>
              )}
              {error && <p role="alert">{m.social_error()}</p>}
            </div>
          </form>
        </dialog>
      )}
    </>
  );
}
