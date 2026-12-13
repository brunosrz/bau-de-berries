import { m } from "../../paraglide/messages";
import { AVATAR_PRESETS } from "./avatarPresets";
import AvatarMark from "./AvatarMark";

interface AvatarPickerProps {
  /** Currently chosen preset id, or null for the initial-circle fallback. */
  value: string | null;
  onChange: (avatarKey: string | null) => void;
  /** Used to render the "no preset" option's initial. */
  name: string;
  disabled?: boolean;
}

function avatarLabel(id: string): string {
  switch (id) {
    case "marquee-01":
      return m.store_avatar_solid();
    case "marquee-02":
      return m.store_avatar_ring();
    case "marquee-03":
      return m.store_avatar_half();
    case "marquee-04":
      return m.store_avatar_bulb();
    case "marquee-05":
      return m.store_avatar_bars();
    case "marquee-06":
      return m.store_avatar_corner();
    case "marquee-07":
      return m.store_avatar_diamond();
    case "marquee-08":
      return m.store_avatar_slash();
    case "marquee-09":
      return m.store_avatar_eclipse();
    case "marquee-10":
      return m.store_avatar_grid();
    case "marquee-11":
      return m.store_avatar_arc();
    case "marquee-12":
      return m.store_avatar_pillar();
    default:
      return m.store_avatar();
  }
}

/**
 * A radio group, not a listbox: choosing an avatar is picking one of a small
 * set of visible options, which is what radios are for. Rendering it as real
 * <input type="radio"> elements (visually hidden, styled through their labels)
 * means arrow-key navigation, the roving tab stop, and screen-reader group
 * semantics all come from the platform instead of being reimplemented.
 *
 * The first option clears the choice rather than being a thirteenth mark — the
 * initial circle is a legitimate destination, not just what you get before you
 * decide.
 */
export default function AvatarPicker({
  value,
  onChange,
  name,
  disabled = false,
}: AvatarPickerProps) {
  return (
    <fieldset className="avatar-picker" disabled={disabled}>
      <legend className="form-label">{m.store_avatar()}</legend>

      <div className="avatar-picker-grid">
        <label
          className={`avatar-option${value === null ? "is-selected" : ""}`}
          title={m.store_avatar_initial()}
        >
          <input
            type="radio"
            name="avatarKey"
            value=""
            checked={value === null}
            onChange={() => onChange(null)}
          />
          <AvatarMark avatarKey={null} name={name} size="44px" />
          <span className="sr-only">{m.store_avatar_initial()}</span>
        </label>

        {AVATAR_PRESETS.map((preset) => (
          <label
            key={preset.id}
            className={`avatar-option${value === preset.id ? "is-selected" : ""}`}
            title={avatarLabel(preset.id)}
          >
            <input
              type="radio"
              name="avatarKey"
              value={preset.id}
              checked={value === preset.id}
              onChange={() => onChange(preset.id)}
            />
            <AvatarMark avatarKey={preset.id} name={name} size="44px" />
            <span className="sr-only">{avatarLabel(preset.id)}</span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}
