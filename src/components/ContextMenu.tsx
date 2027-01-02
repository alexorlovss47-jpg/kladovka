/** Контекстное меню для файла и для пустого места. */

import { useEffect, useRef } from "react";
import type { Dict } from "../i18n";
import type { ClipboardState } from "../types";
import { Icon, type IconName } from "./Icon";

export type MenuTarget =
  | { kind: "entry"; path: string; isDir: boolean }
  | { kind: "empty" };

type Props = {
  t: Dict;
  x: number;
  y: number;
  target: MenuTarget;
  selectionSize: number;
  clipboard: ClipboardState | null;
  isFavorite: boolean;
  dualPane: boolean;
  onClose: () => void;
  onOpen: () => void;
  onReveal: () => void;
  onShare: () => void;
  onOpenWith: () => void;
  onRename: () => void;
  onTrash: () => void;
  onCopy: () => void;
  onCut: () => void;
  onPaste: () => void;
  onNewFolder: () => void;
  onNewFile: () => void;
  onRefresh: () => void;
  onToggleFavorite: () => void;
  onOpenInOtherPane: () => void;
  onNewWindow: () => void;
  onToggleHidden: () => void;
  onArchive: () => void;
  onExtract?: () => void;
  canExtract?: boolean;
  archivesBusy?: boolean;
  onExplain?: () => void;
  onSpaceMap?: () => void;
};

export function ContextMenu(props: Props) {
  const { t, x, y, target, onClose } = props;
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onDown = (ev: MouseEvent) => {
      if (ref.current && !ref.current.contains(ev.target as Node)) onClose();
    };
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") onClose();
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [onClose]);

  // Не даём меню выехать за пределы окна.
  const style: React.CSSProperties = {
    left: Math.min(x, window.innerWidth - 230),
    top: Math.min(y, window.innerHeight - 340),
  };

  const Item = ({
    label,
    onClick,
    disabled,
    danger,
    ico,
  }: {
    label: string;
    onClick: () => void;
    disabled?: boolean;
    danger?: boolean;
    ico?: IconName;
  }) => (
    <button
      className={"menu-item" + (danger ? " danger" : "")}
      disabled={disabled}
      onClick={() => {
        onClose();
        onClick();
      }}
    >
      {ico && <span className="menu-ico"><Icon name={ico} /></span>} {label}
    </button>
  );

  const Sep = () => <div className="menu-sep" />;

  return (
    <div className="menu ctx-menu" ref={ref} style={style}>
      {target.kind === "entry" ? (
        <>
          <Item label={t.open} onClick={props.onOpen} ico="open" />
          <Item label={t.openWith} onClick={props.onOpenWith} ico="open" />
          <Item label={t.revealInFinder} onClick={props.onReveal} ico="reveal" />
          <Item label={t.share} onClick={props.onShare} ico="share" />
          <Sep />
          <Item
            label={
              props.selectionSize > 1
                ? `${t.copy} (${props.selectionSize})`
                : t.copy
            }
            onClick={props.onCopy}
            ico="copy"
          />
          <Item
            label={props.selectionSize > 1 ? `${t.cut} (${props.selectionSize})` : t.cut}
            onClick={props.onCut}
            ico="cut"
          />
          <Item label={t.paste} onClick={props.onPaste} disabled={!props.clipboard} ico="paste" />
          <Sep />
          <Item
            label={t.rename}
            onClick={props.onRename}
            disabled={props.selectionSize > 1}
            ico="rename"
          />
          <Item label={t.trash} onClick={props.onTrash} danger ico="trash" />
          <Sep />
          <Item
            label={t.extraArchive}
            onClick={props.onArchive}
            disabled={props.archivesBusy}
            ico="archive"
          />
          {props.canExtract && props.onExtract && (
            <Item
              label={t.extraExtract}
              onClick={props.onExtract}
              disabled={props.archivesBusy}
              ico="extract"
            />
          )}
          <Sep />
          <Item
            label={props.isFavorite ? t.removeFromFavorites : t.addToFavorites}
            onClick={props.onToggleFavorite}
            ico="star"
          />
          {target.isDir && props.onExplain && (
            <Item label={t.explainTitle} onClick={props.onExplain} ico="layers" />
          )}
          {target.isDir && props.onSpaceMap && (
            <Item label={t.spaceTitle} onClick={props.onSpaceMap} ico="pie" />
          )}
          {target.isDir && props.dualPane && (
            <Item label={t.openInOtherPane} onClick={props.onOpenInOtherPane} ico="move-pane" />
          )}
          {target.isDir && <Item label={t.newWindow} onClick={props.onNewWindow} ico="window" />}
        </>
      ) : (
        <>
          <Item label={t.newFolder} onClick={props.onNewFolder} ico="new-folder" />
          <Item label={t.newFile} onClick={props.onNewFile} ico="new-file" />
          <Sep />
          <Item label={t.paste} onClick={props.onPaste} disabled={!props.clipboard} ico="paste" />
          <Sep />
          <Item label={t.refresh} onClick={props.onRefresh} ico="refresh" />
          <Item label={t.showHidden} onClick={props.onToggleHidden} ico="eye" />
          <Item label={t.newWindow} onClick={props.onNewWindow} ico="window" />
        </>
      )}
    </div>
  );
}
