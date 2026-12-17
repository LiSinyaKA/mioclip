import { Canvas, Path2D, token } from "nsh";
import type { TokenColorKey } from "./Icon";

export const MAX_INLINE_SVG_BYTES = 8 * 1024;
export const MAX_SVG_PRIMITIVES = 128;

export interface SvgStyleState {
  fill: string | null;
  stroke: string | null;
  strokeWidth: number;
  lineCap: "butt" | "round" | "square";
  lineJoin: "miter" | "round" | "bevel";
  hasExplicitFill: boolean;
  hasExplicitStroke: boolean;
}

export type SvgPrimitive =
  | { kind: "path"; d: string; style: SvgStyleState }
  | { kind: "circle"; cx: number; cy: number; r: number; style: SvgStyleState }
  | { kind: "ellipse"; cx: number; cy: number; rx: number; ry: number; style: SvgStyleState }
  | { kind: "rect"; x: number; y: number; w: number; h: number; rx: number; ry: number; style: SvgStyleState }
  | { kind: "line"; x1: number; y1: number; x2: number; y2: number; style: SvgStyleState }
  | { kind: "poly"; points: number[]; closed: boolean; style: SvgStyleState };

export interface ParsedSvg {
  minX: number;
  minY: number;
  width: number;
  height: number;
  primitives: SvgPrimitive[];
}

const PARSED_CACHE = new Map<string, ParsedSvg | null>();
const MAX_CACHE_ENTRIES = 128;

const NAMED_COLORS = new Set([
  "black",
  "white",
  "red",
  "green",
  "blue",
  "gray",
  "grey",
  "orange",
  "yellow",
  "purple",
  "pink",
  "cyan",
  "indigo",
  "teal",
  "amber",
  "emerald",
  "silver",
  "navy",
  "maroon",
  "olive",
  "lime",
  "aqua",
  "fuchsia",
]);

export function utf8ByteLength(text: string): number {
  let bytes = 0;
  for (let i = 0; i < text.length; i++) {
    const code = text.charCodeAt(i);
    if (code <= 0x7f) {
      bytes += 1;
    } else if (code <= 0x7ff) {
      bytes += 2;
    } else if (code >= 0xd800 && code <= 0xdbff && i + 1 < text.length) {
      const next = text.charCodeAt(i + 1);
      if (next >= 0xdc00 && next <= 0xdfff) {
        bytes += 4;
        i += 1;
      } else {
        bytes += 3;
      }
    } else {
      bytes += 3;
    }
  }
  return bytes;
}

export function isInlineSvg(value?: string | null): boolean {
  if (!value) return false;
  const trimmed = value.trim().toLowerCase();
  return trimmed.startsWith("<svg") && trimmed.includes("</svg>");
}

function sanitizeColor(raw: string | undefined): string | null | undefined {
  if (raw === undefined) return undefined;
  const val = raw.trim();
  if (!val) return undefined;
  const lower = val.toLowerCase();
  if (lower === "none" || lower === "transparent") return null;
  if (lower === "currentcolor") return "currentColor";
  if (/^#([0-9a-f]{3}|[0-9a-f]{4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(val)) return val;
  if (/^rgba?\(\s*\d{1,3}\s*,\s*\d{1,3}\s*,\s*\d{1,3}(\s*,\s*(0|1|0?\.\d+))?\s*\)$/i.test(val)) {
    return val;
  }
  if (NAMED_COLORS.has(lower)) return lower;
  return undefined;
}

function parseAttrs(raw: string): Record<string, string> {
  const attrs: Record<string, string> = {};
  const re = /([a-zA-Z_:][\w:.-]*)\s*=\s*(?:"([^"]*)"|'([^']*)')/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(raw)) !== null) {
    attrs[m[1].toLowerCase()] = m[2] ?? m[3] ?? "";
  }
  return attrs;
}

function num(val: string | undefined, fallback = 0): number {
  if (val === undefined) return fallback;
  const parsed = Number.parseFloat(val.replace(/px$/i, "").trim());
  return Number.isFinite(parsed) ? parsed : fallback;
}

function parsePoints(raw: string | undefined): number[] {
  if (!raw) return [];
  const matches = raw.match(/[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?/g);
  if (!matches) return [];
  const out: number[] = [];
  for (const tokenStr of matches) {
    const v = Number.parseFloat(tokenStr);
    if (Number.isFinite(v)) out.push(v);
  }
  return out.length >= 4 ? out : [];
}

function mergeStyle(parent: SvgStyleState, attrs: Record<string, string>): SvgStyleState {
  const next: SvgStyleState = { ...parent };
  const fill = sanitizeColor(attrs.fill);
  if (fill !== undefined) {
    next.fill = fill;
    next.hasExplicitFill = true;
  }
  const stroke = sanitizeColor(attrs.stroke);
  if (stroke !== undefined) {
    next.stroke = stroke;
    next.hasExplicitStroke = true;
  }
  if (attrs["stroke-width"] !== undefined) {
    const sw = num(attrs["stroke-width"], next.strokeWidth);
    if (sw > 0 && sw <= 64) next.strokeWidth = sw;
  }
  const cap = attrs["stroke-linecap"]?.trim().toLowerCase();
  if (cap === "butt" || cap === "round" || cap === "square") next.lineCap = cap;
  const join = attrs["stroke-linejoin"]?.trim().toLowerCase();
  if (join === "miter" || join === "round" || join === "bevel") next.lineJoin = join;
  return next;
}

function finalizePaint(style: SvgStyleState): SvgStyleState {
  if (!style.hasExplicitFill && !style.hasExplicitStroke) {
    return { ...style, fill: "currentColor" };
  }
  return style;
}

export function parseInlineSvg(raw: string): ParsedSvg | null {
  const trimmed = raw.trim();
  const cached = PARSED_CACHE.get(trimmed);
  if (cached !== undefined) return cached;

  const store = (result: ParsedSvg | null): ParsedSvg | null => {
    if (PARSED_CACHE.size >= MAX_CACHE_ENTRIES) {
      const oldest = PARSED_CACHE.keys().next().value;
      if (oldest !== undefined) PARSED_CACHE.delete(oldest);
    }
    PARSED_CACHE.set(trimmed, result);
    return result;
  };

  if (!isInlineSvg(trimmed) || utf8ByteLength(trimmed) > MAX_INLINE_SVG_BYTES) {
    return store(null);
  }

  const cleaned = trimmed
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<\s*(script|style|defs|metadata|title|desc)\b[^>]*>[\s\S]*?<\/\s*\1\s*>/gi, "")
    .replace(/<\s*(script|style|defs)\b[^>]*\/\s*>/gi, "");

  const svgOpen = /<\s*svg\b([^>]*)>/i.exec(cleaned);
  if (!svgOpen) return store(null);

  const rootAttrs = parseAttrs(svgOpen[1] ?? "");
  let minX = 0;
  let minY = 0;
  let width = num(rootAttrs.width, 24);
  let height = num(rootAttrs.height, 24);
  if (rootAttrs.viewbox) {
    const parts = rootAttrs.viewbox
      .trim()
      .split(/[\s,]+/)
      .map((s) => Number.parseFloat(s));
    if (parts.length === 4 && parts.every(Number.isFinite) && parts[2] > 0 && parts[3] > 0) {
      [minX, minY, width, height] = parts;
    }
  }
  if (!(width > 0 && height > 0)) return store(null);

  const baseStyle = mergeStyle(
    {
      fill: "currentColor",
      stroke: null,
      strokeWidth: 1.8,
      lineCap: "round",
      lineJoin: "round",
      hasExplicitFill: false,
      hasExplicitStroke: false,
    },
    rootAttrs,
  );

  const stack: SvgStyleState[] = [baseStyle];
  const primitives: SvgPrimitive[] = [];
  const tagRe = /<\s*(\/?)\s*([a-zA-Z][\w:-]*)\b([^>]*?)(\/?)\s*>/g;
  let tagMatch: RegExpExecArray | null;

  while ((tagMatch = tagRe.exec(cleaned)) !== null) {
    if (primitives.length >= MAX_SVG_PRIMITIVES) break;
    const isClose = tagMatch[1] === "/";
    const tag = tagMatch[2].toLowerCase();
    const rawAttrs = tagMatch[3] ?? "";
    const selfClosing = tagMatch[4] === "/";

    if (tag === "svg") continue;
    if (tag === "g") {
      if (isClose) {
        if (stack.length > 1) stack.pop();
      } else if (!selfClosing) {
        stack.push(mergeStyle(stack[stack.length - 1], parseAttrs(rawAttrs)));
      }
      continue;
    }
    if (isClose) continue;

    const attrs = parseAttrs(rawAttrs);
    const style = finalizePaint(mergeStyle(stack[stack.length - 1], attrs));
    if (style.fill === null && style.stroke === null) continue;

    if (tag === "path") {
      const d = attrs.d?.trim();
      if (d) primitives.push({ kind: "path", d, style });
    } else if (tag === "circle") {
      const r = num(attrs.r, 0);
      if (r > 0) {
        primitives.push({ kind: "circle", cx: num(attrs.cx), cy: num(attrs.cy), r, style });
      }
    } else if (tag === "ellipse") {
      const rx = num(attrs.rx, 0);
      const ry = num(attrs.ry, 0);
      if (rx > 0 && ry > 0) {
        primitives.push({ kind: "ellipse", cx: num(attrs.cx), cy: num(attrs.cy), rx, ry, style });
      }
    } else if (tag === "rect") {
      const w = num(attrs.width, 0);
      const h = num(attrs.height, 0);
      if (w > 0 && h > 0) {
        primitives.push({
          kind: "rect",
          x: num(attrs.x),
          y: num(attrs.y),
          w,
          h,
          rx: Math.max(0, num(attrs.rx, num(attrs.ry, 0))),
          ry: Math.max(0, num(attrs.ry, num(attrs.rx, 0))),
          style,
        });
      }
    } else if (tag === "line") {
      primitives.push({
        kind: "line",
        x1: num(attrs.x1),
        y1: num(attrs.y1),
        x2: num(attrs.x2),
        y2: num(attrs.y2),
        style,
      });
    } else if (tag === "polyline" || tag === "polygon") {
      const pts = parsePoints(attrs.points);
      if (pts.length >= 4) {
        primitives.push({ kind: "poly", points: pts, closed: tag === "polygon", style });
      }
    }
  }

  if (primitives.length === 0) return store(null);
  return store({ minX, minY, width, height, primitives });
}

export function SvgIcon(props: {
  svg: string;
  size?: number;
  tone?: TokenColorKey;
  color?: string;
  monochrome?: boolean;
  class?: string;
}) {
  const size = () => props.size ?? 16;

  return (
    <Canvas
      class={props.class}
      style={{ width: size(), height: size() }}
      draw={(cx, dim) => {
        const parsed = parseInlineSvg(props.svg);
        if (!parsed) return;

        const themeColor = props.color ?? token(props.tone ?? "foreground");
        const scale = Math.min(dim.width / parsed.width, dim.height / parsed.height);
        const offsetX = (dim.width - parsed.width * scale) / 2 - parsed.minX * scale;
        const offsetY = (dim.height - parsed.height * scale) / 2 - parsed.minY * scale;

        cx.save();
        cx.translate(offsetX, offsetY);
        cx.scale(scale, scale);

        const resolvePaint = (paint: string | null) => {
          if (paint === null) return null;
          if (props.monochrome || paint === "currentColor") return themeColor;
          return paint;
        };

        for (const item of parsed.primitives) {
          const fillCol = resolvePaint(item.style.fill);
          const strokeCol = resolvePaint(item.style.stroke);
          if (!fillCol && !strokeCol) continue;

          cx.lineWidth = item.style.strokeWidth;
          cx.lineCap = item.style.lineCap;
          cx.lineJoin = item.style.lineJoin;
          if (fillCol) cx.fillStyle = fillCol;
          if (strokeCol) cx.strokeStyle = strokeCol;

          if (item.kind === "path") {
            const p = new Path2D(item.d);
            if (fillCol) cx.fill(p);
            if (strokeCol) cx.stroke(p);
          } else {
            cx.beginPath();
            if (item.kind === "circle") {
              cx.arc(item.cx, item.cy, item.r, 0, Math.PI * 2);
            } else if (item.kind === "ellipse") {
              cx.ellipse(item.cx, item.cy, item.rx, item.ry, 0, 0, Math.PI * 2);
            } else if (item.kind === "rect") {
              const r = Math.min(item.rx, item.w / 2, item.h / 2);
              if (r > 0) cx.roundRect(item.x, item.y, item.w, item.h, r);
              else cx.rect(item.x, item.y, item.w, item.h);
            } else if (item.kind === "line") {
              cx.moveTo(item.x1, item.y1);
              cx.lineTo(item.x2, item.y2);
            } else {
              cx.moveTo(item.points[0], item.points[1]);
              for (let i = 2; i + 1 < item.points.length; i += 2) {
                cx.lineTo(item.points[i], item.points[i + 1]);
              }
              if (item.closed) cx.closePath();
            }
            if (fillCol && item.kind !== "line") cx.fill();
            if (strokeCol) cx.stroke();
          }
        }

        cx.restore();
      }}
    />
  );
}
