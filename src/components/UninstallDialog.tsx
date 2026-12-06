/** Диалог подтверждения удаления программы в Корзину. */

import type { Dict } from "../i18n";
import type { AppEntry } from "../types";

type Props = {
  t: Dict;
  app: AppEntry;
  /** null — нет ошибки; строка — текст отказа от бэкенда. */
  error: string | null;
  busy: boolean;
  onConfirm: () => void;
  onCancel: () => void;
};

export function UninstallDialog({ t, app, error, busy, onConfirm, onCancel }: Props) {
  const denied = !!error && /permission|недостаточно прав/i.test(error);
  return (
    // unslop-anything-ignore clickable-div
    <div className="modal-backdrop" onClick={busy ? undefined : onCancel}>
      {/* unslop-anything-ignore clickable-div */}
      <div className="modal" onClick={(ev) => ev.stopPropagation()}>
        <div className="modal-title">{t.uninstallTitle}</div>
        <div className="conflict-body">
          {t.uninstallBody.replace("{name}", `«${app.name}»`)}
        </div>
        {error && (
          <div className="conflict-warn">
            {denied ? t.uninstallDeniedHint : error}
          </div>
        )}
        <div className="modal-actions">
          <button className="act" onClick={onCancel} disabled={busy}>
            {t.cancel}
          </button>
          <button className="act danger" onClick={onConfirm} disabled={busy}>
            {busy ? "…" : t.uninstallConfirm}
          </button>
        </div>
      </div>
    </div>
  );
}