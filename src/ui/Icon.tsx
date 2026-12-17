import { Canvas, Path2D, token, type Tokens } from "nsh";


export type IconName =
  | "gauge"
  | "sliders"
  | "appWindow"
  | "filter"
  | "activity"
  | "settings"
  | "play"
  | "pause"
  | "plus"
  | "search"
  | "chevronDown"
  | "chevronRight"
  | "chevronLeft"
  | "chevronUp"
  | "check"
  | "x"
  | "trash"
  | "copy"
  | "clock"
  | "shield"
  | "shieldAlert"
  | "lock"
  | "unlock"
  | "arrowDown"
  | "arrowUp"
  | "gitBranch"
  | "code"
  | "layers"
  | "moreHorizontal"
  | "zap"
  | "wifiOff"
  | "rotateCcw"
  | "folder"
  | "file"
  | "alertCircle"
  | "grip"
  | "info"
  | "globe"
  | "edit"
  | "externalLink"
  | "barChart"
  | "paste"
  | "link"
  | "mail"
  | "translate"
  | "scissors"
  | "terminal"
  | "calculator"
  | "github"
  | "sparkles"
  | "bookmark"
  | "bookOpen"
  | "mapPin"
  | "shoppingBag"
  | "film"
  | "music"
  | "volume2"
  | "hash"
  | "type"
  | "listOrdered"
  | "fileText"
  | "checkSquare"
  | "camera"
  | "cloud"
  | "cloudDownload"
  | "package"
  | "dollarSign"
  | "calendar"
  | "share2"
  | "star"
  | "wand"
  | "braces"
  | "key"
  | "separatorVertical"
  | "download"
  | "upload"
  | "heart"
  | "flag"
  | "tag"
  | "bell"
  | "alignLeft"
  | "quote"
  | "messageSquare"
  | "send"
  | "atSign"
  | "phone"
  | "mic"
  | "headphones"
  | "bug"
  | "cpu"
  | "database"
  | "server"
  | "wrench"
  | "eye"
  | "qrCode"
  | "box"
  | "archive"
  | "clipboard"
  | "image"
  | "video"
  | "compass"
  | "sun"
  | "moon"
  | "creditCard"
  | "flame"
  | "rocket"
  | "coffee"
  | "lightbulb"
  | "briefcase"
  | "home"
  | "user"
  | "users"
  | "palette"
  | "pencil"
  | "atom"
  | "dna"
  | "graduationCap"
  | "shuffle"
  | "arrowUpDown"
  | "unlink"
  | "sigma"
  | "percent"
  | "eraser"
  | "award"
  | "leaf"
  | "newspaper";

export type TokenColorKey = {
  [K in keyof Tokens]: Tokens[K] extends string ? K : never;
}[keyof Tokens];

export interface IconProps {
  name: IconName;
  size?: number;
  tone?: TokenColorKey;
  color?: string;
  strokeWidth?: number;
  class?: string;
}

type ShapeSpec =
  | { kind: "path"; d: string; fill?: boolean }
  | { kind: "circle"; cx: number; cy: number; r: number; fill?: boolean }
  | { kind: "rect"; x: number; y: number; w: number; h: number; rx?: number; fill?: boolean };

const ICON_SHAPES: Record<IconName, ShapeSpec[]> = {
  gauge: [
    { kind: "path", d: "M12 14l4-4" },
    { kind: "path", d: "M3.34 19a10 10 0 1 1 17.32 0" },
    { kind: "circle", cx: 12, cy: 14, r: 1.5, fill: true },
  ],
  sliders: [
    { kind: "path", d: "M4 21v-7" },
    { kind: "path", d: "M4 10V3" },
    { kind: "path", d: "M12 21v-9" },
    { kind: "path", d: "M12 8V3" },
    { kind: "path", d: "M20 21v-5" },
    { kind: "path", d: "M20 12V3" },
    { kind: "path", d: "M2 14h4" },
    { kind: "path", d: "M10 8h4" },
    { kind: "path", d: "M18 16h4" },
  ],
  appWindow: [
    { kind: "rect", x: 3, y: 4, w: 18, h: 16, rx: 3 },
    { kind: "path", d: "M3 9h18" },
    { kind: "circle", cx: 6.5, cy: 6.5, r: 0.8, fill: true },
    { kind: "circle", cx: 9.5, cy: 6.5, r: 0.8, fill: true },
  ],
  filter: [
    { kind: "path", d: "M22 3H2l8 9.46V19l4 2v-8.54L22 3z" },
  ],
  activity: [
    { kind: "path", d: "M22 12h-4l-3 9L9 3l-3 9H2" },
  ],
  settings: [
    { kind: "circle", cx: 12, cy: 12, r: 3 },
    {
      kind: "path",
      d: "M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.08a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.08a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z",
    },
  ],
  play: [
    { kind: "path", d: "M7 5l12 7-12 7V5z", fill: true },
  ],
  pause: [
    { kind: "rect", x: 6, y: 5, w: 4, h: 14, rx: 1, fill: true },
    { kind: "rect", x: 14, y: 5, w: 4, h: 14, rx: 1, fill: true },
  ],
  plus: [
    { kind: "path", d: "M12 5v14" },
    { kind: "path", d: "M5 12h14" },
  ],
  search: [
    { kind: "circle", cx: 11, cy: 11, r: 7 },
    { kind: "path", d: "m20 20-3.5-3.5" },
  ],
  chevronDown: [{ kind: "path", d: "m6 9 6 6 6-6" }],
  chevronRight: [{ kind: "path", d: "m9 6 6 6-6 6" }],
  chevronLeft: [{ kind: "path", d: "m15 18-6-6 6-6" }],
  chevronUp: [{ kind: "path", d: "m18 15-6-6-6 6" }],
  check: [{ kind: "path", d: "m5 12 4.5 4.5L19 7" }],
  x: [
    { kind: "path", d: "m18 6-12 12" },
    { kind: "path", d: "m6 6 12 12" },
  ],
  trash: [
    { kind: "path", d: "M3 6h18" },
    { kind: "path", d: "M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" },
    { kind: "path", d: "M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6" },
  ],
  copy: [
    { kind: "rect", x: 9, y: 9, w: 11, h: 11, rx: 2 },
    { kind: "path", d: "M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" },
  ],
  clock: [
    { kind: "circle", cx: 12, cy: 12, r: 9 },
    { kind: "path", d: "M12 7v5l3 2" },
  ],
  shield: [
    { kind: "path", d: "M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" },
  ],
  shieldAlert: [
    { kind: "path", d: "M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" },
    { kind: "path", d: "M12 8v4" },
    { kind: "circle", cx: 12, cy: 16, r: 0.9, fill: true },
  ],
  lock: [
    { kind: "rect", x: 5, y: 11, w: 14, h: 10, rx: 2 },
    { kind: "path", d: "M8 11V7a4 4 0 0 1 8 0v4" },
  ],
  unlock: [
    { kind: "rect", x: 5, y: 11, w: 14, h: 10, rx: 2 },
    { kind: "path", d: "M8 11V7a4 4 0 0 1 7.6-1.7" },
  ],
  arrowDown: [
    { kind: "path", d: "M12 5v14" },
    { kind: "path", d: "m18 13-6 6-6-6" },
  ],
  arrowUp: [
    { kind: "path", d: "M12 19V5" },
    { kind: "path", d: "m6 11 6-6 6 6" },
  ],
  gitBranch: [
    { kind: "path", d: "M6 3v12" },
    { kind: "circle", cx: 18, cy: 6, r: 3 },
    { kind: "circle", cx: 6, cy: 18, r: 3 },
    { kind: "path", d: "M18 9a9 9 0 0 1-9 9" },
  ],
  code: [
    { kind: "path", d: "m16 18 6-6-6-6" },
    { kind: "path", d: "m8 6-6 6 6 6" },
  ],
  layers: [
    { kind: "path", d: "M12 3l9 4.5-9 4.5-9-4.5Z" },
    { kind: "path", d: "M3 12l9 4.5 9-4.5" },
    { kind: "path", d: "M3 16.5L12 21l9-4.5" },
  ],
  moreHorizontal: [
    { kind: "circle", cx: 6, cy: 12, r: 1.4, fill: true },
    { kind: "circle", cx: 12, cy: 12, r: 1.4, fill: true },
    { kind: "circle", cx: 18, cy: 12, r: 1.4, fill: true },
  ],
  zap: [
    { kind: "path", d: "M13 2 3 14h9l-1 8 10-12h-9l1-8z" },
  ],
  wifiOff: [
    { kind: "path", d: "M2 2l20 20" },
    { kind: "path", d: "M8.5 16.5a5 5 0 0 1 7 0" },
    { kind: "path", d: "M5 12.859a10 10 0 0 1 5.17-2.69" },
    { kind: "path", d: "M19 12.859a10 10 0 0 0-2.007-1.523" },
    { kind: "circle", cx: 12, cy: 20, r: 1, fill: true },
  ],
  rotateCcw: [
    { kind: "path", d: "M3 12a9 9 0 1 0 3-6.7L3 8" },
    { kind: "path", d: "M3 3v5h5" },
  ],
  folder: [
    { kind: "path", d: "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" },
  ],
  file: [
    { kind: "path", d: "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z" },
    { kind: "path", d: "M14 2v4a2 2 0 0 0 2 2h4" },
  ],
  grip: [
    ...[6,12,18].flatMap(cy=>[9,15].map(cx=>({kind:'circle' as const,cx,cy,r:1.35,fill:true}))),
  ],
  alertCircle: [
    { kind: "circle", cx: 12, cy: 12, r: 9 },
    { kind: "path", d: "M12 7v6" },
    { kind: "circle", cx: 12, cy: 16, r: 0.9, fill: true },
  ],
  info: [
    { kind: "circle", cx: 12, cy: 12, r: 9 },
    { kind: "path", d: "M12 16v-4" },
    { kind: "circle", cx: 12, cy: 8, r: 0.9, fill: true },
  ],
  globe: [
    { kind: "circle", cx: 12, cy: 12, r: 9 },
    { kind: "path", d: "M3 12h18" },
    { kind: "path", d: "M12 3a14 14 0 0 1 0 18" },
    { kind: "path", d: "M12 3a14 14 0 0 0 0 18" },
  ],
  edit: [
    { kind: "path", d: "M12 20h9" },
    { kind: "path", d: "M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z" },
  ],
  externalLink: [
    { kind: "path", d: "M15 3h6v6" },
    { kind: "path", d: "M10 14 21 3" },
    { kind: "path", d: "M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" },
  ],
  barChart: [
    { kind: "path", d: "M6 20v-6" },
    { kind: "path", d: "M12 20V5" },
    { kind: "path", d: "M18 20v-10" },
  ],
  paste: [
    { kind: "path", d: "M15 2H9a1 1 0 0 0-1 1v2a1 1 0 0 0 1 1h6a1 1 0 0 0 1-1V3a1 1 0 0 0-1-1z" },
    { kind: "path", d: "M18 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2" },
    { kind: "path", d: "m10.5 12.5-2 2 2 2" },
    { kind: "path", d: "m14 14.5 2.5 2.5-4 4" },
  ],
  link: [
    { kind: "circle", cx: 12, cy: 12, r: 9 },
    { kind: "path", d: "M3 12h18" },
    { kind: "path", d: "M12 3a15 15 0 0 1 0 18" },
    { kind: "path", d: "M12 3a15 15 0 0 0 0 18" },
  ],
  mail: [
    { kind: "rect", x: 3, y: 5, w: 18, h: 14, rx: 2 },
    { kind: "path", d: "m3 7 9 6 9-6" },
  ],
  translate: [
    { kind: "path", d: "m5 8 6 6" },
    { kind: "path", d: "m4 14 6-6 2-3" },
    { kind: "path", d: "M2 5h12" },
    { kind: "path", d: "M7 2h1" },
    { kind: "path", d: "m22 22-5-10-5 10" },
    { kind: "path", d: "M14 18h6" },
  ],
  scissors: [
    { kind: "circle", cx: 6, cy: 6, r: 3 },
    { kind: "circle", cx: 6, cy: 18, r: 3 },
    { kind: "path", d: "M20 4 8.12 15.88" },
    { kind: "path", d: "M14.47 14.48 20 20" },
    { kind: "path", d: "M8.12 8.12 12 12" },
  ],
  terminal: [
    { kind: "path", d: "M4 17l6-6-6-6" },
    { kind: "path", d: "M12 19h8" },
  ],
  calculator: [
    { kind: "rect", x: 4, y: 2, w: 16, h: 20, rx: 2 },
    { kind: "path", d: "M8 6h8" },
    { kind: "path", d: "M16 14v4" },
    { kind: "circle", cx: 8, cy: 10, r: 0.9, fill: true },
    { kind: "circle", cx: 12, cy: 10, r: 0.9, fill: true },
    { kind: "circle", cx: 16, cy: 10, r: 0.9, fill: true },
    { kind: "circle", cx: 8, cy: 14, r: 0.9, fill: true },
    { kind: "circle", cx: 12, cy: 14, r: 0.9, fill: true },
    { kind: "circle", cx: 8, cy: 18, r: 0.9, fill: true },
    { kind: "circle", cx: 12, cy: 18, r: 0.9, fill: true },
  ],
  github: [
    {
      kind: "path",
      d: "M10.226 17.284c-2.965-.36-5.054-2.493-5.054-5.256 0-1.123.404-2.336 1.078-3.144-.292-.741-.247-2.314.09-2.965.898-.112 2.111.36 2.83 1.01.853-.269 1.752-.404 2.853-.404 1.1 0 1.999.135 2.807.382.696-.629 1.932-1.1 2.83-.988.315.606.36 2.179.067 2.942.72.854 1.101 2 1.101 3.167 0 2.763-2.089 4.852-5.098 5.234.763.494 1.28 1.572 1.28 2.807v2.336c0 .674.561 1.056 1.235.786 4.066-1.55 7.255-5.615 7.255-10.646C23.5 6.188 18.334 1 11.978 1 5.62 1 .5 6.188.5 12.545c0 4.986 3.167 9.12 7.435 10.669.606.225 1.19-.18 1.19-.786V20.63a2.9 2.9 0 0 1-1.078.224c-1.483 0-2.359-.808-2.987-2.313-.247-.607-.517-.966-1.034-1.033-.27-.023-.359-.135-.359-.27 0-.27.45-.471.898-.471.652 0 1.213.404 1.797 1.235.45.651.921.943 1.483.943.561 0 .92-.202 1.437-.719.382-.381.674-.718.944-.943",
      fill: true,
    },
  ],
  sparkles: [
    { kind: "path", d: "M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z" },
    { kind: "path", d: "M20 3v4" },
    { kind: "path", d: "M22 5h-4" },
  ],
  bookmark: [
    { kind: "path", d: "m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z" },
  ],
  bookOpen: [
    { kind: "path", d: "M12 7v14" },
    { kind: "path", d: "M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z" },
  ],
  mapPin: [
    { kind: "path", d: "M20 10c0 4.993-5.539 10.193-7.399 11.799a1 1 0 0 1-1.202 0C9.539 20.193 4 14.993 4 10a8 8 0 0 1 16 0" },
    { kind: "circle", cx: 12, cy: 10, r: 3 },
  ],
  shoppingBag: [
    { kind: "path", d: "M6 2 3 6v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6l-3-4Z" },
    { kind: "path", d: "M3 6h18" },
    { kind: "path", d: "M16 10a4 4 0 0 1-8 0" },
  ],
  film: [
    { kind: "rect", x: 2, y: 2, w: 20, h: 20, rx: 2.18 },
    { kind: "path", d: "M7 2v20" },
    { kind: "path", d: "M17 2v20" },
    { kind: "path", d: "M2 12h20" },
    { kind: "path", d: "M2 7h5" },
    { kind: "path", d: "M2 17h5" },
    { kind: "path", d: "M17 17h5" },
    { kind: "path", d: "M17 7h5" },
  ],
  music: [
    { kind: "path", d: "M9 18V5l12-2v13" },
    { kind: "circle", cx: 6, cy: 18, r: 3 },
    { kind: "circle", cx: 18, cy: 16, r: 3 },
  ],
  volume2: [
    { kind: "path", d: "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z" },
    { kind: "path", d: "M15.54 8.46a5 5 0 0 1 0 7.07" },
    { kind: "path", d: "M19.07 4.93a10 10 0 0 1 0 14.14" },
  ],
  hash: [
    { kind: "path", d: "M4 9h16" },
    { kind: "path", d: "M4 15h16" },
    { kind: "path", d: "M10 3 8 21" },
    { kind: "path", d: "M16 3l-2 18" },
  ],
  type: [
    { kind: "path", d: "M4 7V4h16v3" },
    { kind: "path", d: "M9 20h6" },
    { kind: "path", d: "M12 4v16" },
  ],
  listOrdered: [
    { kind: "path", d: "M10 6h11" },
    { kind: "path", d: "M10 12h11" },
    { kind: "path", d: "M10 18h11" },
    { kind: "path", d: "M4 6h1v4" },
    { kind: "path", d: "M4 10h2" },
    { kind: "path", d: "M6 18H4c0-1 2-2 2-3s-1-1.5-2-1" },
  ],
  fileText: [
    { kind: "path", d: "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z" },
    { kind: "path", d: "M14 2v4a2 2 0 0 0 2 2h4" },
    { kind: "path", d: "M10 9H8" },
    { kind: "path", d: "M16 13H8" },
    { kind: "path", d: "M16 17H8" },
  ],
  checkSquare: [
    { kind: "path", d: "m9 11 3 3L22 4" },
    { kind: "path", d: "M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11" },
  ],
  camera: [
    { kind: "path", d: "M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z" },
    { kind: "circle", cx: 12, cy: 13, r: 3 },
  ],
  cloud: [
    { kind: "path", d: "M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z" },
  ],
  cloudDownload: [
    { kind: "path", d: "M12 13v8l-4-4" },
    { kind: "path", d: "m12 21 4-4" },
    { kind: "path", d: "M4.393 15.269A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.436 8.284" },
  ],
  package: [
    { kind: "path", d: "M11 21.73a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73z" },
    { kind: "path", d: "M12 22V12" },
    { kind: "path", d: "m3.3 7 8.7 5 8.7-5" },
  ],
  dollarSign: [
    { kind: "path", d: "M12 2v20" },
    { kind: "path", d: "M17 5H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 0 1 0 7H6" },
  ],
  calendar: [
    { kind: "path", d: "M8 2v4" },
    { kind: "path", d: "M16 2v4" },
    { kind: "rect", x: 3, y: 4, w: 18, h: 18, rx: 2 },
    { kind: "path", d: "M3 10h18" },
  ],
  share2: [
    { kind: "circle", cx: 18, cy: 5, r: 3 },
    { kind: "circle", cx: 6, cy: 12, r: 3 },
    { kind: "circle", cx: 18, cy: 19, r: 3 },
    { kind: "path", d: "m8.59 13.51 6.83 3.98" },
    { kind: "path", d: "m15.41 6.51-6.82 3.98" },
  ],
  star: [
    { kind: "path", d: "M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z" },
  ],
  wand: [
    { kind: "path", d: "m21.64 3.64-1.28-1.28a1.21 1.21 0 0 0-1.72 0L2.36 18.64a1.21 1.21 0 0 0 0 1.72l1.28 1.28a1.2 1.2 0 0 0 1.72 0L21.64 5.36a1.2 1.2 0 0 0 0-1.72" },
    { kind: "path", d: "m14 7 3 3" },
    { kind: "path", d: "M5 6v4" },
    { kind: "path", d: "M19 14v4" },
    { kind: "path", d: "M10 2v2" },
    { kind: "path", d: "M7 8H3" },
    { kind: "path", d: "M21 16h-4" },
    { kind: "path", d: "M11 3H9" },
  ],
  braces: [
    { kind: "path", d: "M8 3H7a2 2 0 0 0-2 2v5a2 2 0 0 1-2 2 2 2 0 0 1 2 2v5c0 1.1.9 2 2 2h1" },
    { kind: "path", d: "M16 21h1a2 2 0 0 0 2-2v-5c0-1.1.9-2 2-2a2 2 0 0 1-2-2V5a2 2 0 0 0-2-2h-1" },
  ],
  key: [
    { kind: "path", d: "m15.5 7.5 2.3 2.3a1 1 0 0 0 1.4 0l2.1-2.1a1 1 0 0 0 0-1.4L19 4" },
    { kind: "path", d: "m21 2-9.6 9.6" },
    { kind: "circle", cx: 7.5, cy: 15.5, r: 5.5 },
  ],
  separatorVertical: [
    { kind: "path", d: "M12 4v16" },
    { kind: "path", d: "m8 9-3 3 3 3" },
    { kind: "path", d: "m16 9 3 3-3 3" },
  ],
  download: [
    { kind: "path", d: "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" },
    { kind: "path", d: "M7 10l5 5 5-5" },
    { kind: "path", d: "M12 15V3" },
  ],
  upload: [
    { kind: "path", d: "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" },
    { kind: "path", d: "M17 8l-5-5-5 5" },
    { kind: "path", d: "M12 3v12" },
  ],
  heart: [
    { kind: "path", d: "M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z" },
  ],
  flag: [
    { kind: "path", d: "M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z" },
    { kind: "path", d: "M4 22v-7" },
  ],
  tag: [
    { kind: "path", d: "M12.586 2.586A2 2 0 0 0 11.172 2H4a2 2 0 0 0-2 2v7.172a2 2 0 0 0 .586 1.414l8.704 8.704a2.426 2.426 0 0 0 3.42 0l6.58-6.58a2.426 2.426 0 0 0 0-3.42z" },
    { kind: "circle", cx: 7.5, cy: 7.5, r: 0.75, fill: true },
  ],
  bell: [
    { kind: "path", d: "M10.268 21a2 2 0 0 0 3.464 0" },
    { kind: "path", d: "M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326" },
  ],
  alignLeft: [
    { kind: "path", d: "M21 6H3" },
    { kind: "path", d: "M15 12H3" },
    { kind: "path", d: "M17 18H3" },
  ],
  quote: [
    { kind: "path", d: "M16 3a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2 1 1 0 0 1 1 1v1a2 2 0 0 1-2 2 1 1 0 0 0-1 1v2a1 1 0 0 0 1 1 6 6 0 0 0 6-6V5a2 2 0 0 0-2-2z" },
    { kind: "path", d: "M5 3a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2 1 1 0 0 1 1 1v1a2 2 0 0 1-2 2 1 1 0 0 0-1 1v2a1 1 0 0 0 1 1 6 6 0 0 0 6-6V5a2 2 0 0 0-2-2z" },
  ],
  messageSquare: [
    { kind: "path", d: "M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" },
  ],
  send: [
    { kind: "path", d: "M14.536 21.686a.5.5 0 0 0 .937-.024l6.5-19a.496.496 0 0 0-.635-.635l-19 6.5a.5.5 0 0 0-.024.937l7.93 3.18a2 2 0 0 1 1.112 1.11z" },
    { kind: "path", d: "m21.854 2.147-10.94 10.939" },
  ],
  atSign: [
    { kind: "circle", cx: 12, cy: 12, r: 4 },
    { kind: "path", d: "M16 8v5a3 3 0 0 0 6 0v-1a10 10 0 1 0-4 8" },
  ],
  phone: [
    { kind: "path", d: "M22 16.92v3a2 2 0 0 1-2.18 2 19.79 19.79 0 0 1-8.63-3.07 19.5 19.5 0 0 1-6-6 19.79 19.79 0 0 1-3.07-8.67A2 2 0 0 1 4.11 2h3a2 2 0 0 1 2 1.72 12.84 12.84 0 0 0 .7 2.81 2 2 0 0 1-.45 2.11L8.09 9.91a16 16 0 0 0 6 6l1.27-1.27a2 2 0 0 1 2.11-.45 12.84 12.84 0 0 0 2.81.7A2 2 0 0 1 22 16.92z" },
  ],
  mic: [
    { kind: "path", d: "M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z" },
    { kind: "path", d: "M19 10v2a7 7 0 0 1-14 0v-2" },
    { kind: "path", d: "M12 19v3" },
  ],
  headphones: [
    { kind: "path", d: "M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3" },
  ],
  bug: [
    { kind: "path", d: "m8 2 1.88 1.88" },
    { kind: "path", d: "M14.12 3.88 16 2" },
    { kind: "path", d: "M9 7.13v-1a3.003 3.003 0 1 1 6 0v1" },
    { kind: "path", d: "M12 20c-3.3 0-6-2.7-6-6v-3a4 4 0 0 1 4-4h4a4 4 0 0 1 4 4v3c0 3.3-2.7 6-6 6" },
    { kind: "path", d: "M12 20v-9" },
    { kind: "path", d: "M6.53 9C4.6 8.8 3 7.1 3 5" },
    { kind: "path", d: "M6 13H2" },
    { kind: "path", d: "M3 21c0-2.1 1.7-3.9 3.8-4" },
    { kind: "path", d: "M20.97 5c0 2.1-1.6 3.8-3.5 4" },
    { kind: "path", d: "M22 13h-4" },
    { kind: "path", d: "M17.2 17c2.1.1 3.8 1.9 3.8 4" },
  ],
  cpu: [
    { kind: "rect", x: 4, y: 4, w: 16, h: 16, rx: 2 },
    { kind: "rect", x: 9, y: 9, w: 6, h: 6, rx: 1 },
    { kind: "path", d: "M15 2v2M15 20v2M2 15h2M2 9h2M20 15h2M20 9h2M9 2v2M9 20v2" },
  ],
  database: [
    { kind: "path", d: "M3 5a9 3 0 1 0 18 0 9 3 0 1 0-18 0" },
    { kind: "path", d: "M3 5v14a9 3 0 0 0 18 0V5" },
    { kind: "path", d: "M3 12a9 3 0 0 0 18 0" },
  ],
  server: [
    { kind: "rect", x: 2, y: 2, w: 20, h: 8, rx: 2 },
    { kind: "rect", x: 2, y: 14, w: 20, h: 8, rx: 2 },
    { kind: "path", d: "M6 6h.01" },
    { kind: "path", d: "M6 18h.01" },
  ],
  wrench: [
    { kind: "path", d: "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z" },
  ],
  eye: [
    { kind: "path", d: "M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0" },
    { kind: "circle", cx: 12, cy: 12, r: 3 },
  ],
  qrCode: [
    { kind: "rect", x: 3, y: 3, w: 5, h: 5, rx: 1 },
    { kind: "rect", x: 16, y: 3, w: 5, h: 5, rx: 1 },
    { kind: "rect", x: 3, y: 16, w: 5, h: 5, rx: 1 },
    { kind: "path", d: "M21 16h-3a2 2 0 0 0-2 2v3" },
    { kind: "path", d: "M21 21v.01" },
    { kind: "path", d: "M12 7v3a2 2 0 0 1-2 2H7" },
    { kind: "path", d: "M3 12h.01" },
    { kind: "path", d: "M12 3h.01" },
    { kind: "path", d: "M12 16v.01" },
    { kind: "path", d: "M16 12h1" },
    { kind: "path", d: "M21 12v.01" },
    { kind: "path", d: "M12 21v-1" },
  ],
  box: [
    { kind: "path", d: "M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z" },
    { kind: "path", d: "m3.3 7 8.7 5 8.7-5" },
    { kind: "path", d: "M12 22V12" },
  ],
  archive: [
    { kind: "rect", x: 2, y: 3, w: 20, h: 5, rx: 1 },
    { kind: "path", d: "M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8" },
    { kind: "path", d: "M10 12h4" },
  ],
  clipboard: [
    { kind: "rect", x: 8, y: 2, w: 8, h: 4, rx: 1 },
    { kind: "path", d: "M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2" },
  ],
  image: [
    { kind: "rect", x: 3, y: 3, w: 18, h: 18, rx: 2 },
    { kind: "circle", cx: 9, cy: 9, r: 2 },
    { kind: "path", d: "m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21" },
  ],
  video: [
    { kind: "path", d: "m16 13 5.223 3.482a.5.5 0 0 0 .777-.416V7.87a.5.5 0 0 0-.752-.432L16 10.5" },
    { kind: "rect", x: 2, y: 6, w: 14, h: 12, rx: 2 },
  ],
  compass: [
    { kind: "path", d: "m16.24 7.76-1.804 5.411a2 2 0 0 1-1.265 1.265L7.76 16.24l1.804-5.411a2 2 0 0 1 1.265-1.265z" },
    { kind: "circle", cx: 12, cy: 12, r: 10 },
  ],
  sun: [
    { kind: "circle", cx: 12, cy: 12, r: 4 },
    { kind: "path", d: "M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" },
  ],
  moon: [
    { kind: "path", d: "M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" },
  ],
  creditCard: [
    { kind: "rect", x: 2, y: 5, w: 20, h: 14, rx: 2 },
    { kind: "path", d: "M2 10h20" },
  ],
  flame: [
    { kind: "path", d: "M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z" },
  ],
  rocket: [
    { kind: "path", d: "M4.5 16.5c-1.5 1.26-2 5-2 5s3.74-.5 5-2c.71-.84.7-2.13-.09-2.91a2.18 2.18 0 0 0-2.91-.09z" },
    { kind: "path", d: "m12 15-3-3a22 22 0 0 1 2-3.95A12.88 12.88 0 0 1 22 2c0 2.72-.78 7.5-6 11a22.35 22.35 0 0 1-4 2z" },
    { kind: "path", d: "M9 12H4s.55-3.03 2-4c1.62-1.08 5 0 5 0" },
    { kind: "path", d: "M12 15v5s3.03-.55 4-2c1.08-1.62 0-5 0-5" },
  ],
  coffee: [
    { kind: "path", d: "M10 2v2" },
    { kind: "path", d: "M14 2v2" },
    { kind: "path", d: "M16 8a1 1 0 0 1 1 1v8a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1h14a4 4 0 1 1 0 8h-1" },
    { kind: "path", d: "M6 2v2" },
  ],
  lightbulb: [
    { kind: "path", d: "M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5" },
    { kind: "path", d: "M9 18h6" },
    { kind: "path", d: "M10 22h4" },
  ],
  briefcase: [
    { kind: "path", d: "M16 20V4a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16" },
    { kind: "rect", x: 2, y: 6, w: 20, h: 14, rx: 2 },
  ],
  home: [
    { kind: "path", d: "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8" },
    { kind: "path", d: "M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" },
  ],
  user: [
    { kind: "path", d: "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2" },
    { kind: "circle", cx: 12, cy: 7, r: 4 },
  ],
  users: [
    { kind: "path", d: "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" },
    { kind: "circle", cx: 9, cy: 7, r: 4 },
    { kind: "path", d: "M22 21v-2a4 4 0 0 0-3-3.87" },
    { kind: "path", d: "M16 3.13a4 4 0 0 1 0 7.75" },
  ],
  palette: [
    { kind: "circle", cx: 13.5, cy: 6.5, r: 0.75, fill: true },
    { kind: "circle", cx: 17.5, cy: 10.5, r: 0.75, fill: true },
    { kind: "circle", cx: 8.5, cy: 7.5, r: 0.75, fill: true },
    { kind: "circle", cx: 6.5, cy: 12.5, r: 0.75, fill: true },
    { kind: "path", d: "M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z" },
  ],
  pencil: [
    { kind: "path", d: "M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z" },
    { kind: "path", d: "m15 5 4 4" },
  ],
  atom: [
    { kind: "circle", cx: 12, cy: 12, r: 1, fill: true },
    { kind: "path", d: "M20.2 20.2c2.04-2.03.02-7.36-4.5-11.9-4.54-4.52-9.87-6.54-11.9-4.5-2.04 2.03-.02 7.36 4.5 11.9 4.54 4.52 9.87 6.54 11.9 4.5Z" },
    { kind: "path", d: "M15.7 15.7c4.52-4.54 6.54-9.87 4.5-11.9-2.03-2.04-7.36-.02-11.9 4.5-4.52 4.54-6.54 9.87-4.5 11.9 2.03 2.04 7.36.02 11.9-4.5Z" },
  ],
  dna: [
    { kind: "path", d: "m10 16 1.5 1.5" },
    { kind: "path", d: "m14 8-1.5-1.5" },
    { kind: "path", d: "M15 2c-1.798 1.998-2.518 3.995-2.807 5.993" },
    { kind: "path", d: "m16.5 10.5 1 1" },
    { kind: "path", d: "m17 6-2.891-2.891" },
    { kind: "path", d: "M2 15c6.667-6 13.333 0 20-6" },
    { kind: "path", d: "m20 9 .891.891" },
    { kind: "path", d: "M3.109 14.109 4 15" },
    { kind: "path", d: "m6.5 12.5 1 1" },
    { kind: "path", d: "m7 18 2.891 2.891" },
    { kind: "path", d: "M9 22c1.798-1.998 2.518-3.995 2.807-5.993" },
  ],
  graduationCap: [
    { kind: "path", d: "M21.42 10.922a1 1 0 0 0-.019-1.838L12.83 5.18a2 2 0 0 0-1.66 0L2.6 9.08a1 1 0 0 0 0 1.832l8.57 3.908a2 2 0 0 0 1.66 0z" },
    { kind: "path", d: "M22 10v6" },
    { kind: "path", d: "M6 12.5V16a6 3 0 0 0 12 0v-3.5" },
  ],
  shuffle: [
    { kind: "path", d: "m18 14 4 4-4 4" },
    { kind: "path", d: "m18 2 4 4-4 4" },
    { kind: "path", d: "M2 18h1.973a4 4 0 0 0 3.3-1.7l5.454-8.6a4 4 0 0 1 3.3-1.7H22" },
    { kind: "path", d: "M2 6h1.972a4 4 0 0 1 3.6 2.2" },
    { kind: "path", d: "M22 18h-6.041a4 4 0 0 1-3.3-1.8l-.359-.45" },
  ],
  arrowUpDown: [
    { kind: "path", d: "m21 16-4 4-4-4" },
    { kind: "path", d: "M17 20V4" },
    { kind: "path", d: "m3 8 4-4 4 4" },
    { kind: "path", d: "M7 4v16" },
  ],
  unlink: [
    { kind: "path", d: "m18.84 12.25 1.72-1.71h-.02a5.004 5.004 0 0 0-.12-7.07 5.006 5.006 0 0 0-6.95 0l-1.72 1.71" },
    { kind: "path", d: "m5.17 11.75-1.71 1.71a5.004 5.004 0 0 0 .12 7.07 5.006 5.006 0 0 0 6.95 0l1.71-1.71" },
    { kind: "path", d: "M8 2v3" },
    { kind: "path", d: "M2 8h3" },
    { kind: "path", d: "M16 22v-3" },
    { kind: "path", d: "M22 16h-3" },
  ],
  sigma: [
    { kind: "path", d: "M18 7V5a1 1 0 0 0-1-1H6.5a.5.5 0 0 0-.4.8l4.5 6a2 2 0 0 1 0 2.4l-4.5 6a.5.5 0 0 0 .4.8H17a1 1 0 0 0 1-1v-2" },
  ],
  percent: [
    { kind: "path", d: "M19 5 5 19" },
    { kind: "circle", cx: 6.5, cy: 6.5, r: 2.5 },
    { kind: "circle", cx: 17.5, cy: 17.5, r: 2.5 },
  ],
  eraser: [
    { kind: "path", d: "m7 21-4.3-4.3c-1-1-1-2.5 0-3.4l9.6-9.6c1-1 2.5-1 3.4 0l5.6 5.6c1 1 1 2.5 0 3.4L13 21" },
    { kind: "path", d: "M22 21H7" },
    { kind: "path", d: "m5 11 9 9" },
  ],
  award: [
    { kind: "path", d: "m15.477 12.89 1.515 8.526a.5.5 0 0 1-.81.47l-3.58-2.687a1 1 0 0 0-1.197 0l-3.586 2.686a.5.5 0 0 1-.81-.469l1.514-8.526" },
    { kind: "circle", cx: 12, cy: 8, r: 6 },
  ],
  leaf: [
    { kind: "path", d: "M11 20A7 7 0 0 1 9.8 6.1C15.5 5 17 4.48 19 2c1 2 2 4.18 2 8 0 5.5-4.78 10-10 10Z" },
    { kind: "path", d: "M2 21c0-3 1.85-5.36 5.08-6C9.5 14.52 12 13 13 12" },
  ],
  newspaper: [
    { kind: "path", d: "M15 18h-5" },
    { kind: "path", d: "M18 14h-8" },
    { kind: "path", d: "M4 22h16a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2H8a2 2 0 0 0-2 2v16a2 2 0 0 1-4 0v-9a2 2 0 0 1 2-2h2" },
    { kind: "rect", x: 10, y: 6, w: 8, h: 4, rx: 1 },
  ],
};

export interface IconCategory {
  id: string;
  zh: string;
  en: string;
  icons: IconName[];
}

export const ICON_CATEGORIES: IconCategory[] = [
  {
    id: "common",
    zh: "常用与操作",
    en: "Common & Actions",
    icons: [
      "search", "copy", "paste", "scissors", "link", "externalLink", "share2",
      "download", "upload", "rotateCcw", "check", "checkSquare", "plus", "trash",
      "edit", "pencil", "eraser", "wand", "sparkles", "zap", "star", "heart", "bookmark",
      "mapPin", "flag", "tag", "bell", "sliders", "settings", "filter",
      "shuffle", "arrowUpDown", "unlink",
    ],
  },
  {
    id: "language",
    zh: "语言与文本",
    en: "Language & Text",
    icons: [
      "translate", "globe", "type", "alignLeft", "listOrdered", "quote",
      "bookOpen", "graduationCap", "newspaper", "award", "fileText", "messageSquare",
      "mail", "send", "atSign", "phone", "volume2", "mic", "headphones",
    ],
  },
  {
    id: "dev",
    zh: "开发与工具",
    en: "Dev & Utilities",
    icons: [
      "code", "terminal", "braces", "hash", "gitBranch", "github", "bug",
      "cpu", "database", "server", "wrench", "calculator", "sigma", "percent",
      "atom", "dna", "key", "lock", "unlock", "shield", "eye", "qrCode",
      "layers", "package", "box", "folder", "file", "archive", "clipboard",
    ],
  },
  {
    id: "media",
    zh: "媒体与生活",
    en: "Media & Life",
    icons: [
      "camera", "image", "film", "video", "music", "play", "clock", "calendar",
      "compass", "sun", "moon", "cloud", "leaf", "shoppingBag", "creditCard",
      "dollarSign", "flame", "rocket", "coffee", "lightbulb", "briefcase",
      "home", "user", "users", "palette",
    ],
  },
];

export const PICKABLE_ICONS: IconName[] = ICON_CATEGORIES.flatMap((c) => c.icons);

export const ICON_SEARCH_KEYWORDS: Partial<Record<IconName, string>> = {
  search: "搜索 查找 find",
  copy: "复制 拷贝",
  paste: "粘贴",
  scissors: "剪切 剪刀 cut",
  link: "链接 网址 url",
  externalLink: "打开 外链 browser",
  share2: "分享 转发 share",
  download: "下载 保存",
  upload: "上传 导入",
  rotateCcw: "刷新 重置 更新 undo",
  check: "完成 勾选 确认",
  checkSquare: "待办 任务 清单 todo",
  plus: "添加 新增",
  trash: "删除 清空 移除",
  edit: "编辑 修改",
  pencil: "笔记 书写 编辑",
  wand: "魔法 自动 转换",
  sparkles: "AI 智能 润色 总结",
  zap: "闪电 快捷 运行",
  star: "收藏 星标 推荐",
  heart: "喜欢 收藏 点赞",
  bookmark: "书签 稍后阅读",
  mapPin: "地图 定位 坐标",
  flag: "标记 旗帜",
  tag: "标签 分类",
  bell: "提醒 通知",
  sliders: "参数 设置 调节",
  settings: "设置 配置",
  filter: "过滤 筛选",
  translate: "翻译 语言 language",
  globe: "网页 浏览器 国际 web",
  type: "文字 字体 大小写",
  alignLeft: "段落 排版 文本",
  listOrdered: "列表 排序 编号",
  quote: "引用 摘录",
  bookOpen: "阅读 词典 文档 wiki",
  fileText: "文档 笔记 markdown",
  messageSquare: "聊天 对话 评论 ai",
  mail: "邮件 邮箱 email",
  send: "发送 提交",
  atSign: "邮箱 提及",
  phone: "电话 拨号",
  volume2: "朗读 语音 发音",
  mic: "录音 语音",
  headphones: "音频 播客 听",
  code: "代码 编程 dev",
  terminal: "终端 命令行 shell",
  braces: "json 格式化 代码",
  hash: "正则 哈希 标签",
  gitBranch: "git 分支 版本",
  github: "github 开源 仓库",
  bug: "调试 bug 问题",
  cpu: "芯片 系统 硬件",
  database: "数据库 sql",
  server: "服务器 主机",
  wrench: "工具 修复 维护",
  calculator: "计算 数学",
  key: "密钥 编码 解码",
  lock: "加密 锁定 隐私",
  unlock: "解密 解锁",
  shield: "安全 规则 防护",
  eye: "查看 预览 显示",
  qrCode: "二维码 扫码",
  layers: "层级 扩展 市场",
  package: "扩展 包 插件",
  box: "盒子 容器",
  folder: "文件夹 目录",
  file: "文件",
  archive: "归档 压缩包",
  clipboard: "剪贴板",
  camera: "截图 ocr 相机",
  image: "图片 图像",
  film: "电影 影视 视频",
  video: "视频 录像",
  music: "音乐 歌曲",
  play: "播放 运行",
  clock: "历史 时间 存档",
  calendar: "日历 日期",
  compass: "导航 探索 发现",
  sun: "浅色 晴天 日间",
  moon: "深色 夜间",
  cloud: "云端 同步",
  shoppingBag: "购物 电商 商品",
  creditCard: "支付 信用卡",
  dollarSign: "货币 汇率 价格",
  flame: "热门 趋势",
  rocket: "启动 加速 发布",
  coffee: "休息 咖啡",
  lightbulb: "灵感 提示 想法",
  briefcase: "办公 工作 效率",
  home: "主页 首页",
  user: "用户 账号 个人",
  users: "团队 协作",
  palette: "图标 外观 配色",
  atom: "科学 论文 物理 arxiv wolfram",
  dna: "生物 医学 基因 pubmed",
  graduationCap: "学术 教育 毕业 论文 scholar",
  shuffle: "打乱 随机 洗牌 shuffle",
  arrowUpDown: "排序 反转 升降 reverse sort",
  unlink: "清理 断开 取消链接 clean",
  sigma: "求和 数学 统计 sum",
  percent: "百分比 编码 折扣 url encode",
  eraser: "清除 擦除 去空格 纯文本",
  award: "认证 学术 doi 奖章",
  leaf: "环保 自然 生态 ecosia",
  newspaper: "新闻 文章 资讯 medium",
};

const ICON_NAME_LOOKUP = new Map<string, IconName>(
  (Object.keys(ICON_SHAPES) as IconName[]).flatMap((name) => [
    [name.toLowerCase(), name],
    [name.replace(/[A-Z]/g, (m) => `-${m.toLowerCase()}`), name],
  ]),
);

const ICON_ALIASES: Record<string, IconName> = {
  st: "translate",
  cut: "scissors",
  "open-link": "link",
  ai: "sparkles",
  languages: "translate",
  "external-link": "externalLink",
  "git-commit": "gitBranch",
  "map-pin": "mapPin",
  "book-open": "bookOpen",
  "shopping-bag": "shoppingBag",
  "file-text": "fileText",
  "check-square": "checkSquare",
  "list-ordered": "listOrdered",
  "dollar-sign": "dollarSign",
  "share-2": "share2",
  "volume-2": "volume2",
  "graduation-cap": "graduationCap",
  "arrow-up-down": "arrowUpDown",
};

const ICONIFY_KEYWORD_MAP: Array<[RegExp, IconName]> = [
  [/github/, "github"],
  [/translate|language|deepl|baidu|googletranslate/, "translate"],
  [/search|google|bing|duckduckgo|brave|kagi|yandex|ecosia|startpage|stackoverflow|arxiv|zhihu|v2ex/, "search"],
  [/openai|anthropic|claude|deepseek|sparkle|wand/, "sparkles"],
  [/map|location|pin|amap|osm/, "mapPin"],
  [/amazon|taobao|jd|ebay|shop|cart|bag/, "shoppingBag"],
  [/youtube|bilibili|imdb|film|video|movie|douban|tomato/, "film"],
  [/spotify|music|audio/, "music"],
  [/volume|speak|aloud/, "volume2"],
  [/wikipedia|mdn|devdocs|book|read|goodreads|scholar|pubmed/, "bookOpen"],
  [/bookmark|raindrop|pocket/, "bookmark"],
  [/obsidian|notion|markdown|note|file/, "fileText"],
  [/todoist|task|check/, "checkSquare"],
  [/camera|ocr|photo/, "camera"],
  [/clock|history|archive|wayback|timestamp|time/, "clock"],
  [/hash|regex|md5|sha/, "hash"],
  [/json|braces|code|cyberchef|html/, "braces"],
  [/npm|pypi|crates|docker|package/, "package"],
  [/currency|dollar|exchange/, "dollarSign"],
  [/link|url|shorten|caniuse/, "link"],
  [/scissors|cut/, "scissors"],
  [/calc|math|sum/, "calculator"],
  [/mail|email/, "mail"],
  [/cloud/, "cloud"],
  [/key|lock|rot13|base64|encode/, "key"],
  [/sort|list|shuffle|reverse|comma|join/, "listOrdered"],
  [/text|case|slug|space|width|type/, "type"],
  [/globe|world/, "globe"],
  [/terminal|shell|cmd/, "terminal"],
];

export function resolveIconName(raw?: string | null): IconName | undefined {
  if (!raw) return undefined;
  const trimmed = raw.trim();
  if (!trimmed) return undefined;
  const lower = trimmed.toLowerCase();
  if (lower === "text" || lower === "none" || lower.startsWith("<svg")) {
    return undefined;
  }
  const direct = ICON_NAME_LOOKUP.get(lower) ?? ICON_ALIASES[lower];
  if (direct) return direct;

  if (lower.startsWith("iconify:")) {
    const body = lower.slice("iconify:".length);
    const namePart = body.includes(":") ? body.split(":").slice(1).join("-") : body;
    const match =
      ICON_NAME_LOOKUP.get(namePart) ??
      ICON_ALIASES[namePart] ??
      ICON_NAME_LOOKUP.get(namePart.replace(/-(outline|filled|fill)$/, ""));
    if (match) return match;
    for (const [pattern, target] of ICONIFY_KEYWORD_MAP) {
      if (pattern.test(body)) return target;
    }
  }
  return undefined;
}

export function Icon(props: IconProps) {
  const size = () => props.size ?? 16;
  const strokeWidth = () => props.strokeWidth ?? 1.8;

  return (
    <Canvas
      class={props.class}
      style={{ width: size(), height: size() }}
      draw={(cx, dim) => {
        const col = props.color ?? token(props.tone ?? "foreground");
        const s = Math.min(dim.width, dim.height) / 24;
        cx.scale(s, s);
        cx.strokeStyle = col;
        cx.fillStyle = col;
        cx.lineWidth = strokeWidth();
        cx.lineCap = "round";
        cx.lineJoin = "round";

        for (const item of ICON_SHAPES[props.name]) {
          if (item.kind === "path") {
            const p = new Path2D(item.d);
            if (item.fill) cx.fill(p);
            else cx.stroke(p);
          } else if (item.kind === "circle") {
            cx.beginPath();
            cx.arc(item.cx, item.cy, item.r, 0, Math.PI * 2);
            if (item.fill) cx.fill();
            else cx.stroke();
          } else {
            cx.beginPath();
            cx.roundRect(item.x, item.y, item.w, item.h, item.rx ?? 2);
            if (item.fill) cx.fill();
            else cx.stroke();
          }
        }
      }}
    />
  );
}
