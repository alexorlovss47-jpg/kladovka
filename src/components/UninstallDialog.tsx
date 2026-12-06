/** Диалог подтверждения удаления программы в Корзину. */

import type { Dict } from "../i18n";
import type { AppEntry, LeftoverEntry } from "../types";
import { LeftoversPanel } from "./LeftoversPanel";

type Props = {
  t: Dict;
  app: AppEntry;
  /** null — нет ошибки; строка — текст отказа от бэкенда. */
  error: string | null;
  busy: boolean;
  /** Программа уже в Корзине: диалог остаётся открытым ради хвостов. */
  done: boolean;
  /** null — скан хвостов ещё не запускался/идёт. */
  leftovers: LeftoverEntry[] | null;
  onConfirm: () => void;
  onCancel: () => void;
  onTrashLeftovers: (paths: string[]) => void;
};

export function UninstallDialog({
  t,
  app,
  error,
  busy,
  done,
  leftovers,
  onConfirm,
  onCancel,
  onTrashLeftovers,
}: Props) {
  const denied = !!error && /permission|недостаточно прав/i.test(error);
  const needsAdmin = app.path.startsWith("/Applications/");
  const protectedLeftovers =
    !!error && /permission|недостаточно прав|protected|защищен/i.test(error);
  return (
    // unslop-anything-ignore clickable-div
    <div className="modal-backdrop" onClick={busy ? undefined : onCancel}>
      {/* unslop-anything-ignore clickable-div */}
      <div className="modal uninstall-modal" onClick={(ev) => ev.stopPropagation()}>
        <div className="modal-title">{t.uninstallTitle}</div>
        {done ? (
          <div className="conflict-body">
            {t.uninstallDone.replace("{name}", `«${app.name}»`)}
          </div>
        ) : (
          <div className="conflict-body">
            {t.uninstallBody.replace("{name}", `«${app.name}»`)}
          </div>
        )}
        {needsAdmin && !error && !done && (
          <div className="conflict-warn">{t.uninstallAdminHint}</div>
        )}
        {error && (
          <div className="conflict-warn">
            {denied ? t.uninstallDeniedHint : error}
          </div>
        )}
        {!done && (
          <div className="modal-actions">
            <button className="act" onClick={onCancel} disabled={busy}>
              {t.cancel}
            </button>
            <button className="act danger" onClick={onConfirm} disabled={busy}>
              {busy ? "…" : t.uninstallConfirm}
            </button>
          </div>
        )}
        <div className="modal-title" style={{ marginTop: 16 }}>{t.leftoversTitle}</div>
        {protectedLeftovers && (
          <div className="conflict-warn">{t.leftoversProtected}</div>
        )}
        <LeftoversPanel t={t} leftovers={leftovers} onTrash={onTrashLeftovers} busy={busy} onClose={onCancel} />
      </div>
    </div>
  );
}
