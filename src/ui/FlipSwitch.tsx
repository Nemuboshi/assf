import { computed, signal, View } from "nsh";
import { cx, disabledStyle, toggle } from "./theme";

type KeyEventLike = { key: string };

export type FlipSwitchProps = {
  checked?: boolean;
  disabled?: boolean;
  label?: string;
  onCheckedChange?: (checked: boolean) => void;
};

/**
 * A horizontal rocker inspired by RicoUI's Dither Pop Flip Switch.
 *
 * NSH has no inline SVG, so the housing, cap, screws and engraved marks are
 * Views. pressed / focused / hovered are signals; the checked value stays a
 * prop so the parent owns the state (pass a signal from the caller).
 */
export function FlipSwitch(props: FlipSwitchProps) {
  const pressed = signal(false);
  const hovered = signal(false);
  const focused = signal(false);
  const disabled = computed(() => Boolean(props.disabled));
  const checked = computed(() => Boolean(props.checked));

  function change(next: boolean) {
    if (disabled() || next === checked()) return;
    props.onCheckedChange?.(next);
  }

  function activate() {
    if (disabled()) return;
    change(!checked());
  }

  return (
    <View
      role="switch"
      accessibilityLabel={props.label ?? "开关"}
      accessibilityState={{ checked: checked() }}
      disabled={disabled()}
      focusable={!disabled()}
      onPress={() => {
        pressed.set(false);
        activate();
      }}
      onPressDown={() => {
        if (!disabled()) pressed.set(true);
      }}
      onPressUp={() => pressed.set(false)}
      onFocus={() => focused.set(true)}
      onBlur={() => {
        focused.set(false);
        pressed.set(false);
      }}
      onMouseEnter={() => {
        if (!disabled()) hovered.set(true);
      }}
      onMouseLeave={() => {
        hovered.set(false);
        pressed.set(false);
      }}
      onKeyDown={(event: KeyEventLike) => {
        if (disabled()) return;
        if (event.key === "Enter" || event.key === " ") {
          pressed.set(true);
        } else if (event.key === "ArrowLeft") {
          change(false);
        } else if (event.key === "ArrowRight") {
          change(true);
        } else if (event.key === "Home") {
          change(false);
        } else if (event.key === "End") {
          change(true);
        }
      }}
      onKeyUp={(event: KeyEventLike) => {
        if (disabled()) return;
        if (event.key === "Enter" || event.key === " ") {
          pressed.set(false);
          activate();
        }
      }}
      class={cx(
        toggle.housing,
        disabled() && disabledStyle,
        focused() && !disabled() && toggle.focus,
      )}
    >
      <View
        class={cx(
          toggle.cap,
          checked() ? toggle.capTiltOn : toggle.capTiltOff,
          pressed() && !disabled() && toggle.capPressed,
          hovered() && !disabled() && toggle.hover,
        )}
      >
        <View
          class={cx(
            toggle.offHalf,
            "transition-opacity duration-300",
            checked() ? "opacity-40" : "opacity-100",
          )}
        />
        <View
          class={cx(
            toggle.onHalf,
            "transition-opacity duration-300",
            checked() ? "opacity-100" : "opacity-40",
          )}
        />
        <View class={toggle.divider} />
        <View class={toggle.offMark} />
        <View class={toggle.onMark} />
      </View>

      <View class={cx(toggle.screw, toggle.screwLeft)}>
        <View class={toggle.screwLine} />
      </View>
      <View class={cx(toggle.screw, toggle.screwRight)}>
        <View class={toggle.screwLine} />
      </View>
    </View>
  );
}


