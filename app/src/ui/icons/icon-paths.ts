/**
 * Lucide-style stroke paths used by the app (24×24, stroke 2).
 * Geometry follows Lucide (ISC); see THIRD_PARTY_NOTICES.md.
 */

export type IconCircle = {
  readonly kind: "circle";
  readonly cx: number;
  readonly cy: number;
  readonly r: number;
};

export type IconRect = {
  readonly kind: "rect";
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly rx?: number;
};

export type IconPath = {
  readonly kind: "path";
  readonly d: string;
};

export type IconOp = IconPath | IconCircle | IconRect;

export const ICON_NAMES = [
  "activity",
  "arrow-down",
  "arrow-right",
  "book",
  "bot",
  "branch",
  "bug",
  "code",
  "check",
  "check-circle",
  "chev-down",
  "chev-right",
  "circle",
  "clock",
  "cpu",
  "database",
  "diff",
  "download",
  "doctor",
  "external",
  "eye",
  "feed",
  "fit",
  "file",
  "folder",
  "paperclip",
  "grid",
  "history",
  "hourglass",
  "kanban",
  "key",
  "kill",
  "layers",
  "lightbulb",
  "list",
  "message",
  "minus",
  "moon",
  "pause",
  "pencil",
  "plan",
  "plug",
  "plus",
  "power",
  "ram",
  "refresh",
  "search",
  "server",
  "shield",
  "sliders",
  "spark",
  "square",
  "terminal",
  "trash",
  "user",
  "warn",
  "wrench",
  "x",
  "x-circle",
] as const;

export type IconName = (typeof ICON_NAMES)[number];

const path = (d: string): IconPath => ({ kind: "path", d });
const circle = (cx: number, cy: number, r: number): IconCircle => ({
  kind: "circle",
  cx,
  cy,
  r,
});
const rect = (
  x: number,
  y: number,
  width: number,
  height: number,
  rx?: number,
): IconRect => ({ kind: "rect", x, y, width, height, rx });

export const ICON_PATHS: Record<IconName, readonly IconOp[]> = {
  activity: [path("M22 12h-4l-3 9L9 3l-3 9H2")],
  book: [
    path("M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20"),
  ],
  bot: [
    path("M12 8V4H8"),
    rect(4, 8, 16, 12, 2),
    path("M2 14h2M20 14h2M15 13v2M9 13v2"),
  ],
  branch: [
    path("M6 3v12"),
    circle(18, 6, 3),
    circle(6, 18, 3),
    path("M18 9a9 9 0 0 1-9 9"),
  ],
  bug: [
    path("m8 2 1.88 1.88"),
    path("M14.12 3.88 16 2"),
    path("M9 7.13v-1a3.003 3.003 0 1 1 6 0v1"),
    path("M12 20c-3.3 0-6-2.7-6-6v-3a4 4 0 0 1 4-4h4a4 4 0 0 1 4 4v3c0 3.3-2.7 6-6 6"),
    path("M12 20v-9"),
    path("M6.53 9C4.6 8.8 3 7.1 3 5"),
    path("M6 13H2"),
    path("M3 21c0-2.1 1.7-3.9 3.8-4"),
    path("M20.97 5c0 2.1-1.6 3.8-3.5 4"),
    path("M22 13h-4"),
    path("M17.2 17c2.1.1 3.8 1.9 3.8 4"),
  ],
  code: [path("m16 18 6-6-6-6"), path("m8 6-6 6 6 6")],
  check: [path("M20 6 9 17l-5-5")],
  "check-circle": [circle(12, 12, 10), path("m8.5 12 2.5 2.5 4.5-5")],
  "chev-down": [path("m6 9 6 6 6-6")],
  "chev-right": [path("m9 18 6-6-6-6")],
  circle: [circle(12, 12, 9)],
  clock: [circle(12, 12, 10), path("M12 6v6l4 2")],
  cpu: [
    rect(4, 4, 16, 16, 2),
    rect(9, 9, 6, 6),
    path("M15 2v2M15 20v2M2 15h2M2 9h2M20 15h2M20 9h2M9 2v2M9 20v2"),
  ],
  database: [
    path("M12 8c4.4 0 8-1.3 8-3s-3.6-3-8-3-8 1.3-8 3 3.6 3 8 3"),
    path("M4 5v6c0 1.7 3.6 3 8 3s8-1.3 8-3V5"),
    path("M4 11v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6"),
  ],
  diff: [
    circle(18, 18, 3),
    circle(6, 6, 3),
    path("M13 6h3a2 2 0 0 1 2 2v7"),
    path("M11 18H8a2 2 0 0 1-2-2V9"),
  ],
  doctor: [path("M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"), path("m9 12 2 2 4-4")],
  download: [
    path("M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"),
    path("m7 10 5 5 5-5"),
    path("M12 15V3"),
  ],
  external: [
    path("M15 3h6v6"),
    path("M10 14 21 3"),
    path("M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"),
  ],
  eye: [path("M2 12s3-7 10-7 10 7 10 7-3 7-10 7-10-7-10-7Z"), circle(12, 12, 3)],
  feed: [path("M4 11a9 9 0 0 1 9 9M4 4a16 16 0 0 1 16 16"), circle(5, 19, 1)],
  fit: [
    path("M8 3H5a2 2 0 0 0-2 2v3"),
    path("M21 8V5a2 2 0 0 0-2-2h-3"),
    path("M3 16v3a2 2 0 0 0 2 2h3"),
    path("M16 21h3a2 2 0 0 0 2-2v-3"),
  ],
  file: [
    path("M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"),
    path("M14 2v4a2 2 0 0 0 2 2h4"),
  ],
  folder: [
    path(
      "M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
    ),
  ],
  paperclip: [
    path(
      "m21.44 11.05-9.19 9.19a6 6 0 0 1-8.49-8.49l8.57-8.57A4 4 0 1 1 18 8.84l-8.59 8.57a2 2 0 0 1-2.83-2.83l8.49-8.48",
    ),
  ],
  grid: [
    rect(3, 3, 7, 7),
    rect(14, 3, 7, 7),
    rect(14, 14, 7, 7),
    rect(3, 14, 7, 7),
  ],
  history: [
    path("M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"),
    path("M3 3v5h5"),
    path("M12 7v5l4 2"),
  ],
  hourglass: [
    path(
      "M5 22h14M5 2h14M17 22v-4.17a2 2 0 0 0-.59-1.41L12 12l-4.41 4.42A2 2 0 0 0 7 17.83V22M7 2v4.17a2 2 0 0 0 .59 1.41L12 12l4.41-4.42A2 2 0 0 0 17 6.17V2",
    ),
  ],
  kanban: [rect(3, 3, 18, 18, 2), path("M8 7v7M12 7v4M16 7v9")],
  key: [
    path("m15.5 7.5 2.3 2.3a1 1 0 0 1 0 1.4L15 14l-1.5-1.5"),
    path("M11 13a5 5 0 1 1-2-2l6-6 3 3-6 6"),
    circle(7.5, 15.5, 1.5),
  ],
  kill: [circle(12, 12, 10), path("M4.9 4.9l14.2 14.2")],
  layers: [
    path("M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z"),
    path("M22 12.5 13.5 16.4a2 2 0 0 1-1.66 0L2 12.5"),
    path("M22 17.5 13.5 21.4a2 2 0 0 1-1.66 0L2 17.5"),
  ],
  lightbulb: [
    path("M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5"),
    path("M9 18h6"),
    path("M10 22h4"),
  ],
  list: [path("M9 6h12M9 12h12M9 18h12M4 6h.01M4 12h.01M4 18h.01")],
  message: [path("M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z")],
  minus: [path("M5 12h14")],
  moon: [path("M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z")],
  pause: [rect(6, 4, 4, 16, 1), rect(14, 4, 4, 16, 1)],
  pencil: [
    path("M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"),
    path("m15 5 4 4"),
  ],
  plan: [
    circle(12, 5, 3),
    circle(5, 19, 3),
    circle(19, 19, 3),
    path("M12 8v3l-5 5M12 11l5 5"),
  ],
  plus: [path("M12 5v14M5 12h14")],
  plug: [path("M12 22v-5M9 8V2M15 8V2"), path("M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z")],
  power: [path("M12 2v10"), path("M18.4 6.6a9 9 0 1 1-12.77.04")],
  ram: [
    path(
      "M6 19v-3M10 19v-3M14 19v-3M18 19v-3M8 10V6.5a1.5 1.5 0 0 0-1.5-1.5h0A1.5 1.5 0 0 0 5 6.5V10",
    ),
    path("M19 10V6.5a1.5 1.5 0 0 0-1.5-1.5h0A1.5 1.5 0 0 0 16 6.5V10"),
    rect(3, 10, 18, 6, 2),
  ],
  "arrow-down": [path("M12 5v14"), path("m19 12-7 7-7-7")],
  "arrow-right": [path("M5 12h14"), path("m12 5 7 7-7 7")],
  refresh: [
    path("M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"),
    path("M21 3v5h-5"),
    path("M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"),
    path("M8 16H3v5"),
  ],
  search: [circle(11, 11, 8), path("m21 21-4.3-4.3")],
  server: [rect(2, 2, 20, 8, 2), rect(2, 14, 20, 8, 2), path("M6 6h.01M6 18h.01")],
  shield: [path("M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"), path("M12 8v4M12 16h.01")],
  sliders: [path("M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6")],
  spark: [path("M12 3l1.9 5.8L20 10.7l-5.8 1.9L12 18.5l-1.9-5.9L4 10.7l6.1-1.9z")],
  square: [rect(5, 5, 14, 14, 2)],
  terminal: [
    path("M4 6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2Z"),
    path("m8 10 3 3-3 3M13 16h4"),
  ],
  trash: [
    path("M3 6h18"),
    path("M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"),
    path("M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"),
  ],
  user: [circle(12, 8, 4), path("M4 20c0-4 3.6-7 8-7s8 3 8 7")],
  warn: [
    path("m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"),
    path("M12 9v4M12 17h.01"),
  ],
  wrench: [
    path(
      "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z",
    ),
  ],
  x: [path("M18 6 6 18M6 6l12 12")],
  "x-circle": [circle(12, 12, 10), path("m15 9-6 6M9 9l6 6")],
};

export function isIconName(value: string): value is IconName {
  return (ICON_NAMES as readonly string[]).includes(value);
}
