/**
 * RicoUI-inspired tactile theme for Native Shell (NSH).
 *
 * Every visual decision lives here as Tailwind class strings; components only
 * compose these tokens. NSH resolves the classes natively (no CSS, no DOM),
 * including arbitrary values, gradients, shadows, dark: and ring utilities.
 *
 * Palette / geometry notes
 * - Ink outlines, warm paper, saturated blue hardware, yellow/orange rocker.
 * - Hard bottom shadows read as a physical key; the face carries the gradient.
 * - All label sizes are >= 14pt on purpose: this UI kit targets desktop and
 *   mobile native clients where small copy loses legibility after scaling.
 */

export const palette = {
  ink: "#101940",
  inkDeep: "#080d24",
  paper: "#eef2f9",
  paperDeep: "#e8ecf7",
  paperWarm: "#f3efe4",
  white: "#ffffff",
  steel: "#b8c8e4",
  steelDeep: "#465780",
  mist: "#a8b3cf",
  blue: "#0955ff",
  blueTop: "#3474c8",
  blueFace: "#1957b7",
  blueEdge: "#174da3",
  blueBase: "#12458e",
  blueBaseDeep: "#0b3370",
  orange: "#ff8619",
  yellow: "#ffda00",
  redTop: "#b83d45",
  redFace: "#96272f",
  redEdge: "#8b222b",
  redBase: "#771d25",
  greenTop: "#26815a",
  greenFace: "#115739",
  greenEdge: "#0c5637",
  greenBase: "#0b432d",
  muted: "#8791a8",
  mutedDark: "#64738d",
} as const;

export const radius = {
  key: "rounded-[10px]",
  keyInner: "rounded-[9px]",
  panel: "rounded-[18px]",
  well: "rounded-[14px]",
  switch: "rounded-[26px]",
  switchFace: "rounded-[18px]",
  pill: "rounded-full",
} as const;

export const border = {
  hairline: "border border-[#101940]/10 dark:border-white/10",
  strong: "border border-[#bec5d5] dark:border-[#465269]",
  rim: "border border-[#9baecb] dark:border-[#687c91]",
  ink: "border-2 border-[#101940] dark:border-[#0b1230]",
  heavy: "border-[3px] border-[#101940] dark:border-[#0b1230]",
} as const;

export const surface = {
  page: "flex flex-1 flex-col bg-[#eef2f9] dark:bg-[#10141d]",
  panel:
    "flex flex-col rounded-[18px] border border-[#bec5d5] bg-[#eef2f9] p-6 dark:border-[#465269] dark:bg-[#1d2433]",
  well:
    "flex flex-col rounded-[14px] border border-[#dbe0ed] bg-[#e8ecf7] p-4 dark:border-[#343f55] dark:bg-[#171d2a]",
  card:
    "flex flex-col rounded-[18px] border border-[#bec5d5] bg-white p-5 shadow-[0_10px_28px_#10194014] dark:border-[#465269] dark:bg-[#1d2433]",
} as const;

export const typography = {
  display:
    "text-4xl font-bold tracking-[-0.03em] text-[#101940] dark:text-[#eef3fc]",
  title:
    "text-2xl font-semibold tracking-[-0.02em] text-[#101940] dark:text-[#eef3fc]",
  body: "text-sm text-[#38445c] dark:text-[#a0aec7]",
  muted: "text-sm text-[#8791a8] dark:text-[#64738d]",
  mono: "font-mono text-sm text-[#38445c] dark:text-[#a0aec7]",
} as const;

/** Keyboard focus ring shared by controls. */
export const focusRing = {
  base: "ring-2 ring-offset-2",
  blue:
    "ring-[#2d6dc3] ring-offset-[#eef2f9] dark:ring-[#a4bed9] dark:ring-offset-[#17181d]",
} as const;

export const disabledStyle = "opacity-50";

export const field = {
  control:
    "h-10 w-full rounded-[10px] border border-[#bec5d5] bg-white px-3 text-sm text-[#1c263b] dark:border-[#465269] dark:bg-[#171d2a] dark:text-[#eef3fc]",
  focus:
    "ring-2 ring-[#2d6dc3] ring-offset-2 ring-offset-[#eef2f9] dark:ring-[#a4bed9] dark:ring-offset-[#17181d]",
} as const;

type ButtonSkin = {
  rim: string;
  shadow: string;
  shadowPressed: string;
  face: string;
  faceHover: string;
  facePressed: string;
  text: string;
  iconBorder: string;
  iconFill: string;
  count: string;
  spinner: string;
  ring: string;
};

type ButtonSizeSkin = {
  control: string;
  face: string;
  text: string;
};

export const button = {
  base:
    "relative flex flex-col rounded-[10px] border p-[1px] transition-all duration-150",
  face:
    "flex w-full flex-1 flex-row items-center justify-center gap-2 rounded-[9px] shadow-[inset_0_1px_0_#ffffff40]",
  label: "font-semibold",
  sizes: {
    sm: { control: "min-h-8", face: "px-3 py-1", text: "text-sm" },
    md: { control: "min-h-10", face: "px-4 py-1.5", text: "text-sm" },
    lg: { control: "min-h-11", face: "px-5 py-2", text: "text-base" },
  } as Record<"sm" | "md" | "lg", ButtonSizeSkin>,
  variants: {
    primary: {
      rim: "border-[#174da3] bg-[#12458e] dark:border-[#7b9dc2] dark:bg-[#496888]",
      shadow: "shadow-[0_3px_0_#12458e] dark:shadow-[0_3px_0_#496888]",
      shadowPressed:
        "shadow-[inset_0_1px_2px_#12458e] dark:shadow-[inset_0_1px_2px_#496888]",
      face:
        "bg-[linear-gradient(150deg,#3474c8,#1957b7)] text-white dark:bg-[linear-gradient(150deg,#c0d7f1,#8baed3)] dark:text-[#13263c]",
      faceHover:
        "bg-[linear-gradient(150deg,#3f80d2,#1d61c0)] dark:bg-[linear-gradient(150deg,#cfe2f8,#96b8da)]",
      facePressed:
        "bg-[linear-gradient(150deg,#1957b7,#12458e)] dark:bg-[linear-gradient(150deg,#8baed3,#6f93ba)]",
      text: "text-white dark:text-[#13263c]",
      iconBorder: "border-white dark:border-[#13263c]",
      iconFill: "bg-white dark:bg-[#13263c]",
      count: "bg-white/20 text-white dark:bg-[#13263c]/10 dark:text-[#13263c]",
      spinner:
        "border-white/40 border-t-white dark:border-[#13263c]/30 dark:border-t-[#13263c]",
      ring:
        "ring-[#2d6dc3] ring-offset-[#eef2f9] dark:ring-[#a4bed9] dark:ring-offset-[#17181d]",
    },
    secondary: {
      rim: "border-[#9bb6e0] bg-[#a7c0e3] dark:border-[#607e9e] dark:bg-[#1b2b3e]",
      shadow: "shadow-[0_3px_0_#a7c0e3] dark:shadow-[0_3px_0_#1b2b3e]",
      shadowPressed:
        "shadow-[inset_0_1px_2px_#a7c0e3] dark:shadow-[inset_0_1px_2px_#1b2b3e]",
      face:
        "bg-[linear-gradient(150deg,#f0f5ff,#dbe7fb)] text-[#194c9d] dark:bg-[linear-gradient(150deg,#3b5470,#293e56)] dark:text-[#e3efff]",
      faceHover:
        "bg-[linear-gradient(150deg,#f7faff,#e8f1ff)] dark:bg-[linear-gradient(150deg,#435e7d,#30465f)]",
      facePressed:
        "bg-[linear-gradient(150deg,#dbe7fb,#c9dbf5)] dark:bg-[linear-gradient(150deg,#293e56,#1f3145)]",
      text: "text-[#194c9d] dark:text-[#e3efff]",
      iconBorder: "border-[#194c9d] dark:border-[#e3efff]",
      iconFill: "bg-[#194c9d] dark:bg-[#e3efff]",
      count:
        "bg-[#194c9d]/10 text-[#194c9d] dark:bg-[#e3efff]/10 dark:text-[#e3efff]",
      spinner:
        "border-[#194c9d]/30 border-t-[#194c9d] dark:border-[#e3efff]/30 dark:border-t-[#e3efff]",
      ring:
        "ring-[#5b8bc9] ring-offset-[#eef2f9] dark:ring-[#9bb9dd] dark:ring-offset-[#17181d]",
    },
    outline: {
      rim: "border-[#9baecb] bg-[#b5c3d8] dark:border-[#687c91] dark:bg-[#17212b]",
      shadow: "shadow-[0_3px_0_#b5c3d8] dark:shadow-[0_3px_0_#17212b]",
      shadowPressed:
        "shadow-[inset_0_1px_2px_#b5c3d8] dark:shadow-[inset_0_1px_2px_#17212b]",
      face:
        "bg-[linear-gradient(150deg,#fdfdff,#eef2f9)] text-[#1c263b] dark:bg-[linear-gradient(150deg,#344351,#252f3a)] dark:text-[#eef3fc]",
      faceHover:
        "bg-[linear-gradient(150deg,#ffffff,#f7faff)] dark:bg-[linear-gradient(150deg,#3d4d5e,#2b3744)]",
      facePressed:
        "bg-[linear-gradient(150deg,#eef2f9,#dfe6f0)] dark:bg-[linear-gradient(150deg,#252f3a,#1b242d)]",
      text: "text-[#1c263b] dark:text-[#eef3fc]",
      iconBorder: "border-[#1c263b] dark:border-[#eef3fc]",
      iconFill: "bg-[#1c263b] dark:bg-[#eef3fc]",
      count:
        "bg-[#1c263b]/10 text-[#1c263b] dark:bg-[#eef3fc]/10 dark:text-[#eef3fc]",
      spinner:
        "border-[#1c263b]/30 border-t-[#1c263b] dark:border-[#eef3fc]/30 dark:border-t-[#eef3fc]",
      ring:
        "ring-[#5b8bc9] ring-offset-[#eef2f9] dark:ring-[#9bb9dd] dark:ring-offset-[#17181d]",
    },
    ghost: {
      rim: "border-transparent bg-transparent",
      shadow: "shadow-none",
      shadowPressed: "shadow-none",
      face: "bg-transparent text-[#25549c] dark:text-[#adc8ec] shadow-none",
      faceHover: "bg-[#eaf1fc] dark:bg-[#253747]",
      facePressed: "bg-[#dbe7fb] dark:bg-[#1e2e3e]",
      text: "text-[#25549c] dark:text-[#adc8ec]",
      iconBorder: "border-[#25549c] dark:border-[#adc8ec]",
      iconFill: "bg-[#25549c] dark:bg-[#adc8ec]",
      count:
        "bg-[#25549c]/10 text-[#25549c] dark:bg-[#adc8ec]/10 dark:text-[#adc8ec]",
      spinner:
        "border-[#25549c]/30 border-t-[#25549c] dark:border-[#adc8ec]/30 dark:border-t-[#adc8ec]",
      ring:
        "ring-[#2d6dc3] ring-offset-[#eef2f9] dark:ring-[#a4bed9] dark:ring-offset-[#17181d]",
    },
    destructive: {
      rim: "border-[#8b222b] bg-[#771d25] dark:border-[#bd777f] dark:bg-[#81434b]",
      shadow: "shadow-[0_3px_0_#771d25] dark:shadow-[0_3px_0_#81434b]",
      shadowPressed:
        "shadow-[inset_0_1px_2px_#771d25] dark:shadow-[inset_0_1px_2px_#81434b]",
      face:
        "bg-[linear-gradient(150deg,#b83d45,#96272f)] text-white dark:bg-[linear-gradient(150deg,#f8b7ba,#df8d95)] dark:text-[#421919]",
      faceHover:
        "bg-[linear-gradient(150deg,#c54a52,#a53038)] dark:bg-[linear-gradient(150deg,#ffc7ca,#eaa0a6)]",
      facePressed:
        "bg-[linear-gradient(150deg,#96272f,#771d25)] dark:bg-[linear-gradient(150deg,#df8d95,#c87d86)]",
      text: "text-white dark:text-[#421919]",
      iconBorder: "border-white dark:border-[#421919]",
      iconFill: "bg-white dark:bg-[#421919]",
      count: "bg-white/20 text-white dark:bg-[#421919]/10 dark:text-[#421919]",
      spinner:
        "border-white/40 border-t-white dark:border-[#421919]/30 dark:border-t-[#421919]",
      ring:
        "ring-[#b83d45] ring-offset-[#eef2f9] dark:ring-[#f8b7ba] dark:ring-offset-[#17181d]",
    },
    success: {
      rim: "border-[#0c5637] bg-[#0b432d] dark:border-[#60a481] dark:bg-[#32644e]",
      shadow: "shadow-[0_3px_0_#0b432d] dark:shadow-[0_3px_0_#32644e]",
      shadowPressed:
        "shadow-[inset_0_1px_2px_#0b432d] dark:shadow-[inset_0_1px_2px_#32644e]",
      face:
        "bg-[linear-gradient(150deg,#26815a,#115739)] text-white dark:bg-[linear-gradient(150deg,#a3e4c2,#71c19a)] dark:text-[#123523]",
      faceHover:
        "bg-[linear-gradient(150deg,#2d8f65,#166845)] dark:bg-[linear-gradient(150deg,#b6efcf,#80cda8)]",
      facePressed:
        "bg-[linear-gradient(150deg,#115739,#0b432d)] dark:bg-[linear-gradient(150deg,#71c19a,#5dab86)]",
      text: "text-white dark:text-[#123523]",
      iconBorder: "border-white dark:border-[#123523]",
      iconFill: "bg-white dark:bg-[#123523]",
      count: "bg-white/20 text-white dark:bg-[#123523]/10 dark:text-[#123523]",
      spinner:
        "border-white/40 border-t-white dark:border-[#123523]/30 dark:border-t-[#123523]",
      ring:
        "ring-[#26815a] ring-offset-[#eef2f9] dark:ring-[#a3e4c2] dark:ring-offset-[#17181d]",
    },
  } as Record<
    "primary" | "secondary" | "outline" | "ghost" | "destructive" | "success",
    ButtonSkin
  >,
} as const;

export type ButtonVariant = keyof typeof button.variants;
export type ButtonSize = keyof typeof button.sizes;

/** RicoUI's physical rocker, rebuilt with NSH Views instead of inline SVG. */
export const toggle = {
  housing:
    "relative flex h-[76px] w-[190px] items-center justify-center overflow-hidden rounded-[26px] border-[3px] border-[#101940] bg-[#0955ff] shadow-[0_6px_0_#063bb3] dark:border-[#0b1230] dark:bg-[#1d4ed8] dark:shadow-[0_6px_0_#0b1a4a]",
  cap:
    "relative h-[48px] w-[140px] overflow-hidden rounded-[18px] border-[3px] border-[#101940] bg-[#ffda00] shadow-[inset_0_1px_0_#ffffff66] transition-transform duration-300",
  capTiltOn: "rotate-[7deg]",
  capTiltOff: "rotate-[-7deg]",
  capPressed: "translate-y-[2px]",
  offHalf: "absolute left-0 top-0 h-full w-1/2 bg-[#ff8619]",
  onHalf: "absolute right-0 top-0 h-full w-1/2 bg-[#ffda00]",
  divider:
    "absolute left-1/2 top-0 h-full w-[2px] -translate-x-1/2 bg-[#101940]",
  screw:
    "absolute top-1/2 h-6 w-6 -translate-y-1/2 rounded-full border-2 border-[#101940] bg-[#e1e5ec] shadow-[inset_0_1px_0_#ffffff]",
  screwLeft: "left-[9px]",
  screwRight: "right-[9px]",
  screwLine:
    "absolute left-1/2 top-1/2 h-[2px] w-3 -translate-x-1/2 -translate-y-1/2 rotate-45 rounded-full bg-[#697797]",
  offMark:
    "absolute left-[22px] top-1/2 h-3 w-3 -translate-y-1/2 rounded-full border-[3px] border-[#fffef6]",
  onMark:
    "absolute right-[22px] top-1/2 h-4 w-[4px] -translate-y-1/2 rounded-full bg-[#fffef6]",
  hover: "brightness-105",
  focus:
    "ring-2 ring-[#0955ff] ring-offset-2 ring-offset-[#eef2f9] dark:ring-[#a4bed9] dark:ring-offset-[#17181d]",
} as const;

export function cx(
  ...parts: Array<string | false | null | undefined>
): string {
  return parts.filter(Boolean).join(" ");
}



