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

export type BellButtonProps = {
  label: string;
  variant?: ButtonVariant;
  size?: ButtonSize;
  active?: boolean;
  muted?: boolean;
  count?: number;
  disabled?: boolean;
  fullWidth?: boolean;
  onPress?: () => void;
};

/**
 * Notification button in the same tactile language as Button.
 * The bell is built from Views on purpose: NSH has no inline SVG/DOM.
 */
export function BellButton(props: BellButtonProps) {
  const pressed = signal(false);
  const hovered = signal(false);
  const focused = signal(false);
  const disabled = computed(() => Boolean(props.disabled));

  const size = props.size ?? "md";
  const box = button.sizes[size];
  const skin = computed(() =>
    button.variants[
      props.variant ?? (props.active ? "primary" : "secondary")
    ],
  );

  function activate() {
    if (disabled()) return;
    props.onPress?.();
  }

  return (
    <View
      role="button"
      accessibilityLabel={props.label}
      accessibilityState={{ pressed: Boolean(props.active) }}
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
        skin().rim,
        skin().shadow,
        props.fullWidth && "w-full",
        disabled() && disabledStyle,
        pressed() && !disabled() && "translate-y-[3px]",
        pressed() && !disabled() && skin().shadowPressed,
        focused() && !disabled() && focusRing.base,
        focused() && !disabled() && skin().ring,
      )}
    >
      <View
        class={cx(
          button.face,
          box.face,
          skin().face,
          hovered() && !disabled() && skin().faceHover,
          pressed() && !disabled() && skin().facePressed,
        )}
      >
        <View
          class={cx(
            "relative h-[18px] w-[18px] shrink-0 transition-transform duration-300",
            props.active || pressed() ? "rotate-[-12deg]" : "rotate-0",
            props.muted && "opacity-50",
          )}
        >
          <View
            class={cx(
              "absolute left-[3px] top-[1px] h-[9px] w-[12px] rounded-full border-2",
              skin().iconBorder,
            )}
          />
          <View
            class={cx(
              "absolute bottom-[2px] left-[1px] h-[2px] w-[16px] rounded-full",
              skin().iconFill,
            )}
          />
          <View
            class={cx(
              "absolute bottom-0 left-[7px] h-[4px] w-[4px] rounded-full",
              skin().iconFill,
            )}
          />
          <View
            class={cx(
              "absolute left-[7px] top-[-1px] h-[3px] w-[3px] rounded-full",
              skin().iconFill,
            )}
          />
          {props.muted ? (
            <View
              class={cx(
                "absolute left-[-1px] top-[8px] h-[2px] w-[20px] rotate-45 rounded-full",
                skin().iconFill,
              )}
            />
          ) : null}
        </View>

        <Text class={cx(button.label, skin().text, box.text)}>
          {props.label}
        </Text>

        {props.count != null ? (
          <Text
            class={cx(
              "rounded-full px-2 py-0.5 text-sm leading-none tabular-nums",
              skin().count,
            )}
          >
            {String(props.count)}
          </Text>
        ) : null}
      </View>
    </View>
  );
}


