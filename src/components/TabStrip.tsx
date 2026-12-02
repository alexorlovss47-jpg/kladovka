/** Полоса вкладок панели. */

import type { Dict } from "../i18n";
import type { TabState } from "../types";
import { Icon } from "./Icon";

type Props = {
  t: Dict;
  tabs: TabState[];
  activeTabId: string;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
  onNew: () => void;
};

const tabLabel = (tab: TabState): string => {
  const p = tab.listing?.path ?? tab.history[tab.history.length - 1] ?? "";
  if (!p) return "…";
  return p.slice(p.lastIndexOf("/") + 1) || "/";
};

export function TabStrip({ t, tabs, activeTabId, onSelect, onClose, onNew }: Props) {
  return (
    <div className="tab-strip">
      {tabs.map((tab) => (
        <div
          key={tab.id}
          className={"tab" + (tab.id === activeTabId ? " active" : "")}
          onClick={() => onSelect(tab.id)}
          onKeyDown={(ev) => {
            if (ev.key === "Enter" || ev.key === " ") {
              ev.preventDefault();
              onSelect(tab.id);
            }
          }}
          role="tab"
          tabIndex={0}
          aria-selected={tab.id === activeTabId}
          title={tab.listing?.path ?? ""}
        >
          <span className="tab-name">{tabLabel(tab)}</span>
          {tabs.length > 1 && (
            <button
              className="tab-close"
              title={t.closeTab}
              onClick={(ev) => {
                ev.stopPropagation();
                onClose(tab.id);
              }}
            >
              <Icon name="close" size={12} />
            </button>
          )}
        </div>
      ))}
      <button className="tab-new" onClick={onNew} title={t.newTab}>
        <Icon name="plus" size={14} />
      </button>
    </div>
  );
}
