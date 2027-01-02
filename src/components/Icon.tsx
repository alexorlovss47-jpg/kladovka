/** Единый набор иконок Кладовки. Цвет берётся из currentColor, размер из size. */
import type { CSSProperties } from "react";

export type IconName = keyof typeof ICONS;

type Spec = [tag: "path" | "rect" | "circle" | "line" | "polygon", attrs: Record<string, string | number>];

const ICONS = {
  "back": [["path", {"d": "M15 18l-6-6 6-6"}]],
  "forward": [["path", {"d": "M9 18l6-6-6-6"}]],
  "up": [["path", {"d": "M6 15l6-6 6 6"}]],
  "refresh": [["path", {"d": "M20 12a8 8 0 1 1-2.34-5.66"}], ["path", {"d": "M20 4v5h-5"}]],
  "eye": [["path", {"d": "M2 12c3-5.5 17-5.5 20 0-3 5.5-17 5.5-20 0z"}], ["circle", {"cx": 12, "cy": 12, "r": 3}]],
  "preview": [["rect", {"x": 3, "y": 4, "width": 18, "height": 16, "rx": 2}], ["line", {"x1": 15, "y1": 4, "x2": 15, "y2": 20}]],
  "dual-pane": [["rect", {"x": 3, "y": 4, "width": 18, "height": 16, "rx": 2}], ["line", {"x1": 12, "y1": 4, "x2": 12, "y2": 20}]],
  "view-list": [["line", {"x1": 9, "y1": 6, "x2": 20, "y2": 6}], ["line", {"x1": 9, "y1": 12, "x2": 20, "y2": 12}], ["line", {"x1": 9, "y1": 18, "x2": 20, "y2": 18}], ["circle", {"cx": 4.5, "cy": 6, "r": 1, "fill": "currentColor", "stroke": "none"}], ["circle", {"cx": 4.5, "cy": 12, "r": 1, "fill": "currentColor", "stroke": "none"}], ["circle", {"cx": 4.5, "cy": 18, "r": 1, "fill": "currentColor", "stroke": "none"}]],
  "view-grid": [["rect", {"x": 4, "y": 4, "width": 7, "height": 7, "rx": 1}], ["rect", {"x": 13, "y": 4, "width": 7, "height": 7, "rx": 1}], ["rect", {"x": 4, "y": 13, "width": 7, "height": 7, "rx": 1}], ["rect", {"x": 13, "y": 13, "width": 7, "height": 7, "rx": 1}]],
  "settings": [["line", {"x1": 4, "y1": 7, "x2": 20, "y2": 7}], ["line", {"x1": 4, "y1": 17, "x2": 20, "y2": 17}], ["circle", {"cx": 9, "cy": 7, "r": 2.2, "fill": "var(--ico-bg,#fff)"}], ["circle", {"cx": 15, "cy": 17, "r": 2.2, "fill": "var(--ico-bg,#fff)"}]],
  "keyboard": [["rect", {"x": 2, "y": 6, "width": 20, "height": 12, "rx": 2}], ["line", {"x1": 6, "y1": 10, "x2": 6.01, "y2": 10}], ["line", {"x1": 10, "y1": 10, "x2": 10.01, "y2": 10}], ["line", {"x1": 14, "y1": 10, "x2": 14.01, "y2": 10}], ["line", {"x1": 18, "y1": 10, "x2": 18.01, "y2": 10}], ["line", {"x1": 7, "y1": 14, "x2": 17, "y2": 14}]],
  "close": [["line", {"x1": 6, "y1": 6, "x2": 18, "y2": 18}], ["line", {"x1": 18, "y1": 6, "x2": 6, "y2": 18}]],
  "plus": [["line", {"x1": 12, "y1": 5, "x2": 12, "y2": 19}], ["line", {"x1": 5, "y1": 12, "x2": 19, "y2": 12}]],
  "window": [["rect", {"x": 3, "y": 4, "width": 18, "height": 16, "rx": 2}], ["line", {"x1": 3, "y1": 9, "x2": 21, "y2": 9}]],
  "filter": [["path", {"d": "M3 5h18l-7 8v6l-4 2v-8z"}]],
  "copy": [["rect", {"x": 8, "y": 8, "width": 12, "height": 12, "rx": 2}], ["path", {"d": "M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"}]],
  "cut": [["circle", {"cx": 6, "cy": 6, "r": 3}], ["circle", {"cx": 6, "cy": 18, "r": 3}], ["line", {"x1": 8.1, "y1": 8.1, "x2": 20, "y2": 20}], ["line", {"x1": 8.1, "y1": 15.9, "x2": 20, "y2": 4}]],
  "paste": [["rect", {"x": 6, "y": 4, "width": 12, "height": 17, "rx": 2}], ["rect", {"x": 9, "y": 2, "width": 6, "height": 4, "rx": 1}], ["line", {"x1": 12, "y1": 11, "x2": 12, "y2": 18}], ["path", {"d": "M9 15l3 3 3-3"}]],
  "rename": [["path", {"d": "M4 20h4L19 9l-4-4L4 16z"}], ["line", {"x1": 13.5, "y1": 6.5, "x2": 17.5, "y2": 10.5}]],
  "trash": [["line", {"x1": 4, "y1": 7, "x2": 20, "y2": 7}], ["path", {"d": "M9 7V4h6v3"}], ["path", {"d": "M6 7l1 13h10l1-13"}], ["line", {"x1": 10, "y1": 11, "x2": 10, "y2": 16}], ["line", {"x1": 14, "y1": 11, "x2": 14, "y2": 16}]],
  "open": [["path", {"d": "M14 4h6v6"}], ["line", {"x1": 20, "y1": 4, "x2": 11, "y2": 13}], ["path", {"d": "M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"}]],
  "share": [["circle", {"cx": 18, "cy": 5, "r": 2}], ["circle", {"cx": 6, "cy": 12, "r": 2}], ["circle", {"cx": 18, "cy": 19, "r": 2}], ["line", {"x1": 8, "y1": 11, "x2": 16, "y2": 6}], ["line", {"x1": 8, "y1": 13, "x2": 16, "y2": 18}]],
  "search": [["circle", {"cx": 11, "cy": 11, "r": 7}], ["line", {"x1": 20, "y1": 20, "x2": 16.5, "y2": 16.5}]],
  "reveal": [["path", {"d": "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"}], ["circle", {"cx": 11, "cy": 13, "r": 2.5}], ["line", {"x1": 13, "y1": 15, "x2": 15, "y2": 17}]],
  "star": [["polygon", {"points": "12 3 14.9 9 21.5 9.8 16.6 14.3 17.9 20.8 12 17.5 6.1 20.8 7.4 14.3 2.5 9.8 9.1 9"}]],
  "star-filled": [["polygon", {"points": "12 3 14.9 9 21.5 9.8 16.6 14.3 17.9 20.8 12 17.5 6.1 20.8 7.4 14.3 2.5 9.8 9.1 9", "fill": "currentColor"}]],
  "move-pane": [["path", {"d": "M4 8h14l-4-4"}], ["path", {"d": "M20 16H6l4 4"}]],
  "folder": [["path", {"d": "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"}]],
  "file": [["path", {"d": "M6 3h8l5 5v11a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"}], ["path", {"d": "M14 3v5h5"}]],
  "new-folder": [["path", {"d": "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"}], ["line", {"x1": 12, "y1": 11, "x2": 12, "y2": 17}], ["line", {"x1": 9, "y1": 14, "x2": 15, "y2": 14}]],
  "new-file": [["path", {"d": "M6 3h8l5 5v11a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"}], ["path", {"d": "M14 3v5h5"}], ["line", {"x1": 12, "y1": 11, "x2": 12, "y2": 17}], ["line", {"x1": 9, "y1": 14, "x2": 15, "y2": 14}]],
  "archive": [["rect", {"x": 3, "y": 4, "width": 18, "height": 4, "rx": 1}], ["path", {"d": "M5 8v11a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V8"}], ["line", {"x1": 10, "y1": 12, "x2": 14, "y2": 12}]],
  "extract": [["line", {"x1": 12, "y1": 4, "x2": 12, "y2": 14}], ["path", {"d": "M8 10l4 4 4-4"}], ["line", {"x1": 4, "y1": 18, "x2": 20, "y2": 18}]],
  "pause": [["line", {"x1": 9, "y1": 5, "x2": 9, "y2": 19}], ["line", {"x1": 15, "y1": 5, "x2": 15, "y2": 19}]],
  "play": [["path", {"d": "M8 5l11 7-11 7z"}]],
  "stop": [["rect", {"x": 6, "y": 6, "width": 12, "height": 12, "rx": 2}]],
  "layers": [["polygon", {"points": "12 3 21 8 12 13 3 8"}], ["path", {"d": "M3 13l9 5 9-5"}]],
  "pie": [["path", {"d": "M21.21 15.89A10 10 0 1 1 8 2.83"}], ["path", {"d": "M22 12A10 10 0 0 0 12 2v10z"}]],
  "app": [["rect", {"x": 3, "y": 3, "width": 18, "height": 18, "rx": 5}], ["rect", {"x": 8.5, "y": 8.5, "width": 7, "height": 7, "rx": 1.5}]],
  "chevron": [["path", {"d": "M9 6l6 6-6 6"}]],
  // 0.2.4: иконки типов хвостов
  "cache": [["path", {"d": "M4 6h16v5H4z"}], ["path", {"d": "M6 11v6h12v-6"}], ["line", {"x1": 9, "y1": 14, "x2": 15, "y2": 14}]],
  "gear": [["circle", {"cx": 12, "cy": 12, "r": 3.2}], ["path", {"d": "M12 3v2.2M12 18.8V21M3 12h2.2M18.8 12H21M5.6 5.6l1.6 1.6M16.8 16.8l1.6 1.6M18.4 5.6l-1.6 1.6M7.2 16.8l-1.6 1.6"}]],
  "shield": [["path", {"d": "M12 3l7 3v5.5c0 4.3-2.9 7.7-7 9-4.1-1.3-7-4.7-7-9V6z"}]],
  "clock": [["circle", {"cx": 12, "cy": 12, "r": 8.5}], ["path", {"d": "M12 7v5l3.5 2"}]],
  "warning": [["path", {"d": "M12 4l9 15H3z"}], ["line", {"x1": 12, "y1": 10, "x2": 12, "y2": 14}], ["circle", {"cx": 12, "cy": 16.5, "r": 0.6, "fill": "currentColor", "stroke": "none"}]],
  "check": [["path", {"d": "M4 13l5 5L20 6"}]],
} satisfies Record<string, Spec[]>;

export function Icon({ name, size = 16, title, style }: { name: IconName; size?: number; title?: string; style?: CSSProperties }) {
  const els = ICONS[name];
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden={title ? undefined : true}
      role={title ? "img" : undefined}
      style={style}
    >
      {title && <title>{title}</title>}
      {els.map(([tag, attrs], i) => {
        const Tag = tag as "path";
        return <Tag key={i} {...(attrs as Record<string, string>)} />;
      })}
    </svg>
  );
}
