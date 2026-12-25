/** Превью хвостов программы в ~/Library: список с чекбоксами, удаление выбранного.
 *
 * 0.2.4 — «объясняющее удаление»: у каждого хвоста показываем, что это за
 * тип данных, насколько безопасно его удалять, когда его трогали и вернётся
 * ли он сам. Вердикт приходит с бэкенда (`risk`), UI только переводит ключ.
 */

import { useMemo } from "react";
import type { Dict } from "../i18n";
import type { LeftoverEntry } from "../types";
import { fmtSizeWith } from "../format";
import { Icon } from "./Icon";
import {
  canSelect,
  kindIcon,
  kindLabelKey,
  ownershipLabelKey,
  removabilityLabelKey,
  riskHintKey,
  riskIcon,
  riskLabelKey,
  sortLeftovers,
  touchedText,
} from "../leftovers";

type Props = {
  t: Dict;
  leftovers: LeftoverEntry[] | null;
  /** Выбором владеет родитель (App): основная кнопка диалога должна
   *  видеть отмеченные хвосты, чтобы убрать приложение и их ОДНИМ запросом. */
  checked: Set<string>;
  onToggle: (path: string) => void;
  onCheckAll: () => void;
  onTrash: (paths: string[]) => void;
  busy: boolean;
  onClose?: () => void;
  /** После успешного удаления программы закрывающая кнопка — «Готово», не «Отмена». */
  completed?: boolean;
  /**
   * Режим просмотра (0.2.5, карточка «След программы»): чекбоксы и
   * кнопки удаления не рисуются вовсе — панель только показывает.
   */
  readOnly?: boolean;
};

export function LeftoversPanel({
  t,
  leftovers,
  checked,
  onToggle,
  onCheckAll,
  onTrash,
  busy,
  onClose,
  completed = false,
  readOnly = false,
}: Props) {
  const fmt = useMemo(() => fmtSizeWith(t), [t]);
  // Фиксируем «сейчас» один раз на отрисовку — иначе каждая строка считала
  // бы своё текущее время и подписи разъезжались бы.
  const now = useMemo(() => Math.floor(Date.now() / 1000), []);
  // ВАЖНО: все хуки ДО ранних return. Если useMemo стоит после `if
  // (leftovers === null) return ...`, то при переходе null → массив число
  // хуков меняется (2 → 3) и React падает с «Rendered more hooks than during
  // the previous render» — приложение остаётся с пустым чёрным окном.
  // Симптом был: правый клик по программе → диалог → загрузка хвостов → краш.
  const ordered = useMemo(() => sortLeftovers(leftovers ?? []), [leftovers]);
  const allChecked = (leftovers ?? []).every((l) => checked.has(l.path));

  if (leftovers === null) {
    return <div className="conflict-body">{t.leftoversLoading}</div>;
  }
  if (leftovers.length === 0) {
    return (
      <div>
        <div className="conflict-body">{t.leftoversNone}</div>
        {onClose && (
          <div className="modal-actions">
            <button className="act" onClick={onClose} disabled={busy}>
              {completed ? t.done : t.cancel}
            </button>
          </div>
        )}
      </div>
    );
  }
  return (
    <div>
      <div className="conflict-body">{t.leftoversBody}</div>
      <div className="leftovers-list">
        {ordered.map((l) => {
          const touched = touchedText(t, l.modified, now);
          const Row = readOnly ? "div" : "label";
          // Защищённый системой хвост убрать нельзя — чекбокс неактивен,
          // иначе обещание «удалится» не сдержится.
          const selectable = canSelect(l.removability);
          return (
            <Row key={l.path} className="leftover-row">
              {!readOnly && (
                <input
                  type="checkbox"
                  checked={checked.has(l.path)}
                  disabled={busy || !selectable}
                  onChange={() => onToggle(l.path)}
                />
              )}
              <span className={`leftover-kind risk-${l.risk}`} title={t[riskHintKey(l.risk)]}>
                <Icon name={kindIcon(l.kind)} size={14} />
              </span>
              <span className="leftover-main">
                <span className="leftover-title">
                  <span className="leftover-kind-name">{t[kindLabelKey(l.kind)]}</span>
                  <span className={`leftover-badge risk-${l.risk}`}>
                    <Icon name={riskIcon(l.risk)} size={11} />
                    {t[riskLabelKey(l.risk)]}
                  </span>
                </span>
                <span className="leftover-path" title={l.path}>
                  {l.path.replace(/^.*Library\//, "Library/")}
                </span>
                <span className="leftover-meta">
                  {l.files > 1 ? `${l.files} · ` : ""}
                  {l.size_unknown ? t.leftoverSizeUnknown : fmt(l.bytes)}
                  {touched ? ` · ${touched}` : ""}
                  {l.will_return ? ` · ${t.leftoverWillReturn}` : ""}
                  {` · ${t[ownershipLabelKey(l.ownership)]}`}
                  {l.removability !== "normal"
                    ? ` · ${t[removabilityLabelKey(l.removability)]}`
                    : ""}
                </span>
              </span>
            </Row>
          );
        })}
      </div>
      {!readOnly && (
        <div className="leftovers-footer">
          <div className="modal-actions">
            <button className="act" disabled={busy} onClick={onCheckAll}>
              {allChecked ? t.uncheckAll : t.checkAll}
            </button>
            <button
              className="act danger"
              disabled={busy || checked.size === 0}
              onClick={() => onTrash([...checked])}
            >
              {t.leftoversTrash.replace("{count}", String(checked.size))}
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
