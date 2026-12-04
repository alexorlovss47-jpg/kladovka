/** Выпадашка под полем поиска: расширенные режимы, дубликаты, крупные файлы. */

import type { Dict } from "../i18n";
import { Icon } from "./Icon";

type Props = {
  t: Dict;
  query: string;
  onAdvanced: () => void;
  onDuplicates: () => void;
  onLargest: () => void;
  onClose: () => void;
};

export function SearchMenu({ t, query, onAdvanced, onDuplicates, onLargest, onClose }: Props) {
  return (
    <>
      {/* unslop-anything-ignore clickable-div */}
      <div className="menu-backdrop" onClick={onClose} />
      <div className="search-menu" role="menu">
        <div className="search-menu-label">{t.searchMenuHint}</div>

        <button className="search-menu-item" onClick={onAdvanced} role="menuitem">
          <span className="sm-ico"><Icon name="filter" size={15} /></span>
          <span className="sm-body">
            <span className="sm-title">{t.searchMenuFilter}</span>
            <span className="sm-hint">{t.searchMenuFilterHint}</span>
          </span>
        </button>

        <button className="search-menu-item" onClick={onDuplicates} role="menuitem">
          <span className="sm-ico"><Icon name="copy" size={15} /></span>
          <span className="sm-body">
            <span className="sm-title">{t.searchTabDuplicates}</span>
            <span className="sm-hint">{t.searchDuplicatesHint}</span>
          </span>
        </button>

        <button className="search-menu-item" onClick={onLargest} role="menuitem">
          <span className="sm-ico"><Icon name="layers" size={15} /></span>
          <span className="sm-body">
            <span className="sm-title">{t.searchTabLargest}</span>
            <span className="sm-hint">{t.searchLargestHint}</span>
          </span>
        </button>

        {query.trim() && (
          <>
            <div className="menu-sep" />
            <div className="search-menu-note">
              Enter — {t.searchMenuEnter}
            </div>
          </>
        )}
      </div>
    </>
  );
}
