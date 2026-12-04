/** Плашка «доступна новая версия» над списком файлов. */

import type { Dict } from "../i18n";
import type { ReleaseInfo } from "../hooks/useUpdateCheck";

type Props = {
  t: Dict;
  info: ReleaseInfo;
  onDownload: () => void;
  onDismiss: () => void;
};

export function UpdateBanner({ t, info, onDownload, onDismiss }: Props) {
  return (
    <div className="update-bar" role="status">
      <span className="update-dot" aria-hidden="true" />
      <span className="update-text">
        {t.updateAvailable.replace("{v}", info.latest)}{" "}
        <span className="update-current">{t.updateCurrentLabel.replace("{v}", info.current)}</span>
      </span>
      <button type="button" className="update-go" onClick={onDownload}>
        {t.updateDownload}
      </button>
      <span className="update-restart-hint">{t.updateRestartHint}</span>
      <button
        type="button"
        className="update-close"
        onClick={onDismiss}
        title={t.updateLater}
        aria-label={t.updateLater}
      >
        ✕
      </button>
    </div>
  );
}
