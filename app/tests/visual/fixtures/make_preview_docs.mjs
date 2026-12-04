#!/usr/bin/env node
// Generates ASS fixtures equivalent to design/preview.html's sample documents.
//
// The styles, font names, encodings, dialogue counts and dialogue text mirror
// the preview's simulated `FRIEREN` and `MV` documents, so native screenshots
// exercise the same rows and states. Lookup results still come from the real
// machine, so statuses and file paths legitimately differ from the preview's
// simulated font data.
//
// Run: node make_preview_docs.mjs

import { writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));

const header = (title, playRes) => `[Script Info]
Title: ${title}
ScriptType: v4.00+
WrapStyle: 0
PlayResX: ${playRes[0]}
PlayResY: ${playRes[1]}
ScaledBorderAndShadow: yes

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
`;

const style = ({ name, family, bold, italic, encoding, size = 48 }) =>
  `Style: ${name}, ${family}, ${size}, &H00FFFFFF, &H000000FF, &H00000000, &H80000000, ${bold ? -1 : 0}, ${italic ? -1 : 0}, 0, 0, 100, 100, 0, 0, 1, 2, 0, 2, 10, 10, 10, ${encoding}\n`;

const events = `\n[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
`;

const timestamp = (seconds) => {
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const rest = seconds % 60;
  return `${hours}:${String(minutes).padStart(2, "0")}:${rest.toFixed(2).padStart(5, "0")}`;
};

function dialogues(styleName, count, texts) {
  const lines = [];
  for (let index = 0; index < count; index += 1) {
    const start = 1 + index * 3;
    const text = texts[index % texts.length];
    lines.push(
      `Dialogue: 0,${timestamp(start)},${timestamp(start + 2)},${styleName},,0,0,0,,${text}\n`,
    );
  }
  return lines.join("");
}

const frierenStyles = [
  {
    name: "Default",
    family: "Arial",
    encoding: 1,
    usage: 412,
    texts: [
      "The quick brown fox jumps over the lazy dog.",
      "The quick brown fox jumps over the lazy dog. 0123456789",
    ],
  },
  {
    name: "Chinese",
    family: "Microsoft YaHei UI",
    encoding: 134,
    usage: 286,
    texts: ["愿你走过漫长的夜，仍能看见星光。", "愿你走过漫长的夜，仍能看见星光。葬送的芙莉莲"],
  },
  {
    name: "Typeset",
    family: "方正兰亭准黑_GBK",
    bold: true,
    encoding: 134,
    usage: 92,
    texts: ["葬送のフリーレン", "葬送のフリーレン 第二話 瓦礫の街"],
  },
  {
    name: "JP Sign",
    family: "Source Han Sans HW",
    encoding: 128,
    usage: 64,
    texts: ["永遠の夜を越えて、君に会いに行く。", "永遠の夜を越えて、君に会いに行く。旅立ちの朝"],
  },
  {
    name: "Karaoke",
    family: "Comic Sans MS",
    bold: true,
    italic: true,
    encoding: 0,
    usage: 48,
    texts: ["Karaoke 君の声", "Karaoke 君の声 0123456789"],
  },
  {
    name: "EN Title",
    family: "Neue Haas Grotesk Display Pro 65 Medium",
    encoding: 0,
    usage: 18,
    texts: ["FRIEREN — BEYOND JOURNEY’S END", "FRIEREN — BEYOND JOURNEY’S END 0123456789"],
  },
  {
    name: "Note",
    family: "@SimHei",
    encoding: 134,
    usage: 6,
    texts: ["第二話 ／ 瓦礫の街", "第二話 ／ 瓦礫の街 葬送"],
  },
  {
    name: "Insert Song",
    family: "Iwata Mincho Pro",
    encoding: 128,
    usage: 4,
    texts: ["旅立ちの朝", "旅立ちの朝 君の声"],
  },
];

const mvStyles = [
  {
    name: "Default",
    family: "Arial",
    encoding: 1,
    usage: 96,
    texts: ["Stay with me, through the night.", "Stay with me, through the night. 0123"],
  },
  {
    name: "Title",
    family: "Times New Roman",
    encoding: 1,
    usage: 24,
    texts: ["MUSIC VIDEO", "MUSIC VIDEO 2024"],
  },
  {
    name: "Sign",
    family: "Arial",
    encoding: 1,
    usage: 12,
    texts: ["2024.10 — TOKYO", "2024.10 — TOKYO"],
  },
];

function documentFor(title, playRes, styles) {
  return (
    header(title, playRes) +
    styles.map(style).join("") +
    "\n[Fonts]\nfontname: IwataMinchoPro.otf\n" +
    events +
    styles.map((entry) => dialogues(entry.name, entry.usage, entry.texts)).join("")
  );
}

await writeFile(
  path.join(here, "[Subs] Frieren - 01.ass"),
  documentFor("Frieren 01 sample", [1920, 1080], frierenStyles),
  "utf8",
);
await writeFile(
  path.join(here, "MV - 03.ass"),
  documentFor("MV 03 sample", [1280, 720], mvStyles),
  "utf8",
);
console.log("wrote preview-equivalent ASS fixtures");
