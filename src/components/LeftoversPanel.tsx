/** Превью хвостов программы в ~/Library: список с чекбоксами, удаление выбранного. */

import { useEffect, useMemo, useState } from "react";
import type { Dict } from "../i18n";
import type { LeftoverEntry } from "../types";
import { fmtSizeWith } from "../format";

type Props = {
  t: Dict;
  leftovers: LeftoverEntry[] | null;
  onTrash: (paths: string[]) => void;
  busy: boolean;
  onClose?: () => void;
  /** После успешного удаления программы закрывающая кнопка — «Готово», не «Отмена». */
  completed?: boolean;
};

export function LeftoversPanel({ t, leftovers, onTrash, busy, onClose, completed = false }: Props) {
  const [checked, setChecked] = useState<Set<string>>(new Set());
  const fmt = useMemo(() => fmtSizeWith(t), [t]);

  // Сброс выбора после успешной уборки: иначе повторный клик снова
  // дёргает бэкенд по уже удалённым путям (и парольные диалоги по кругу).
  useEffect(() => {
    setChecked(new Set());
  }, [leftovers]);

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
  const toggle = (path: string) =>
    setChecked((prev) => {
      const next = new Set(prev);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  return (
    <div>
      <div className="conflict-body">{t.leftoversBody}</div>
      <div className="leftovers-list">
        {leftovers.map((l) => (
          <label key={l.path} className="leftover-row">
            <input
              type="checkbox"
              checked={checked.has(l.path)}
              disabled={busy}
              onChange={() => toggle(l.path)}
            />
            <span className="leftover-path" title={l.path}>
              {l.path.replace(/^.*Library\//, "Library/")}
            </span>
            <span className="leftover-size">{fmt(l.bytes)}</span>
          </label>
        ))}
      </div>
      <div className="modal-actions">
        <button
          className="act danger"
          disabled={busy || checked.size === 0}
          onClick={() => onTrash([...checked])}
        >
          {t.leftoversTrash.replace("{count}", String(checked.size))}
        </button>
      </div>
    </div>
  );
}
