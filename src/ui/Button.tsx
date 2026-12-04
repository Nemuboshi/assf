import { computed, signal, Text, View } from "nsh";
import {
  button,
  cx,
  disabledStyle,
  focusRing,
  type ButtonSize,
  type ButtonVariant,
} from "./theme";

type KeyEventLike = { key: string };

export type ButtonProps = {
  label: string;
  variant?: ButtonVariant;
  size?: ButtonSize;
  disabled?: boolean;
  loading?: boolean;
  fullWidth?: boolean;
  onPress?: () => void;
};

/**
 * A RicoUI-style physical key.
 *
 * pressed / focused / hovered are local signals so native desktop and mobile
 * clients keep the exact same tactile states. `disabled` is a computed signal
 * derived from props, so `disabled={busy()}` from the caller stays reactive.
 */
export function Button(props: ButtonProps) {
  const pressed = signal(false);
  const hovered = signal(false);
  const focused = signal(false);
  const disabled = computed(() => Boolean(props.disabled || props.loading));

  const variant = props.variant ?? "primary";
  const size = props.size ?? "md";
  const skin = button.variants[variant];
  const box = button.sizes[size];

  function activate() {
    if (disabled()) return;
    props.onPress?.();
  }

  return (
    <View
      role="button"
      accessibilityLabel={props.label}
      accessibilityState={{ busy: Boolean(props.loading) }}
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
        if (!disabled() && (event.key === "Enter" || event.key === " ")) {
          pressed.set(true);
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
        button.base,
        box.control,
        skin.rim,
        skin.shadow,
        props.fullWidth && "w-full",
        disabled() && disabledStyle,
        pressed() && !disabled() && "translate-y-[3px]",
        pressed() && !disabled() && skin.shadowPressed,
        focused() && !disabled() && focusRing.base,
        focused() && !disabled() && skin.ring,
      )}
    >
      <View
        class={cx(
          button.face,
          box.face,
          skin.face,
          hovered() && !disabled() && skin.faceHover,
          pressed() && !disabled() && skin.facePressed,
        )}
      >
        {props.loading ? (
          <View
            class={cx(
              "h-4 w-4 rounded-full border-2 animate-spin",
              skin.spinner,
            )}
          />
        ) : null}
        <Text class={cx(button.label, skin.text, box.text)}>
          {props.loading ? "处理中…" : props.label}
        </Text>
      </View>
    </View>
  );
}


