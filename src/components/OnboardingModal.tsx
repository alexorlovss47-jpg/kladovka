/** Короткий онбординг при первом запуске: что нажимать в первые минуты. */

import { useEffect } from "react";
import type { Dict } from "../i18n";

type Props = { t: Dict; onClose: () => void };

export function OnboardingModal({ t, onClose }: Props) {
  useEffect(() => {
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === "Enter") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const keys: [string, string][] = [
    ["F6", t.onboardingF6],
    ["Space", t.onboardingSpace],
    ["⌘F", t.onboardingCmdF],
  ];

  return (
    // unslop-anything-ignore clickable-div
    <div className="modal-backdrop" onClick={onClose}>
      {/* unslop-anything-ignore clickable-div */}
      <div className="modal onboarding-modal" onClick={(ev) => ev.stopPropagation()}>
        <div className="modal-title">{t.onboardingTitle}</div>
        <div className="onboarding-intro">{t.onboardingIntro}</div>
        <div className="onboarding-keys">
          {keys.map(([key, label]) => (
            <div className="onboarding-row" key={key}>
              <kbd>{key}</kbd>
              <span>{label}</span>
            </div>
          ))}
        </div>
        <div className="onboarding-row onboarding-note">
          <span className="onboarding-dot" />
          <span>{t.onboardingQueue}</span>
        </div>
        <div className="onboarding-row onboarding-note">
          <span className="onboarding-dot" />
          <span>{t.onboardingShortcuts}</span>
        </div>
        <div className="modal-actions">
          <button className="act primary" onClick={onClose}>
            {t.onboardingGotIt}
          </button>
        </div>
      </div>
    </div>
  );
}
