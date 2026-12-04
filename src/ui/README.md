# NSH UI kit — RicoUI-inspired tactile controls

A small NSH (Native Shell) TSX component set that translates the visual language of
[RicoUI Blocks](https://github.com/ricocc/ricoui-blocks) into native NSH primitives.

No DOM, no inline SVG, no React hooks. Everything is `View` / `Text` / `signal` / `computed`, with
Tailwind-style classes resolved natively by NSH.

## Files

| File | Purpose |
|---|---|
| `theme.ts` | The single source of truth: palette, radii, borders, surfaces, type, button skins, switch classes, `cx()` |
| `Button.tsx` | Tactile keycap button, 6 variants × 3 sizes |
| `BellButton.tsx` | Notification button with a View-drawn bell and count |
| `FlipSwitch.tsx` | Horizontal rocker with housing, cap, screws and engraved marks |
| `Showcase.tsx` | Gallery that mounts all three components |

## Why this shape

RicoUI's look comes from four things, all reproducible with NSH classes:

- **Thick dark ink outlines** (`border-2` / `border-[3px]`).
- **Hard bottom shadows** (`shadow-[0_3px_0_#...]`) that disappear when pressed.
- **Gradients on the face**, not the container, with a separate rim view.
- **Warm/saturated hardware colors**: blue housing, orange/yellow rocker, steel screws.

The original library uses inline SVG for the Flip Switch. NSH has no inline SVG, so the
switch is built from nested Views; the physical read comes from rotation, thick borders,
offset shadows and layered halves rather than vector paths.

## Controls and states

Every interactive component creates its own local signals:

```ts
const pressed = signal(false);
const hovered = signal(false);
const focused = signal(false);
const disabled = computed(() => Boolean(props.disabled || props.loading));
```

- `onPressDown` / `onPressUp` / `onPress` drive `pressed`.
- `onFocus` / `onBlur` drive `focused` (keyboard focus, not just a click).
- `disabled` is a `computed` signal; the `View` also receives `disabled` so NSH removes
  its press handlers and screen readers report it.
- Keyboard: Enter / Space press, and the switch also accepts ArrowLeft / ArrowRight /
  Home / End.

`class={cx(...)}` composes the tokens; pressed also swaps the hard shadow for an inset
shadow and translates the key down by 3pt.

## Usage

Drop `src/ui/` into an NSH TSX app and mount the gallery:

```tsx
import { UiShowcase } from "./ui/Showcase";

export function App() {
  return <UiShowcase />;
}
```

Or use a component directly:

```tsx
import { signal } from "nsh";
import { Button, FlipSwitch } from "./ui";

export function Controls() {
  const on = signal(false);
  return (
    <View class="flex-row items-center gap-4">
      <Button label="保存" variant="primary" onPress={() => {}} />
      <FlipSwitch checked={on()} onCheckedChange={on.set} />
    </View>
  );
}
```

## Font sizes

All UI copy in the kit is 14pt or larger (`text-sm` / `text-base`). This is deliberate:
the previous design used 9–12px metadata and lost legibility on native clients with
font scaling. The theme keeps that floor while preserving the dense RicoUI silhouette.

> `BellButton` is kept as a standalone component-library example. The ASSF app preview does not use notifications/reminders; its toolbar now ends with the primary "打包字体" button.

> `FlipSwitch` is also kept as a standalone component-library example. The ASSF preview uses the titlebar sun/moon control instead of a sidebar switch.
