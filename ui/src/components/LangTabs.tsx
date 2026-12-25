type LangTabsProps = {
  langs: string[];
  activeTab: string;
  counts: Record<string, number>;
  onSelect: (lang: string) => void;
};

const LANG_NAMES: Record<string, string> = {
  en: "English",
  fr: "French",
  pl: "Polish",
};

export function LangTabs({ langs, activeTab, counts, onSelect }: LangTabsProps) {
  if (langs.length === 0) return null;

  return (
    <div className="lang-tabs" role="tablist" aria-label="Filter by language">
      {langs.map((l) => {
        const isActive = l === activeTab;
        const badge = l === "?" ? "?" : l.toUpperCase();
        const label = l === "?" ? "Unknown" : (LANG_NAMES[l] ?? l.toUpperCase());
        return (
          <button
            key={l}
            type="button"
            role="tab"
            aria-selected={isActive}
            className={"lang-tab" + (isActive ? " active" : "")}
            onClick={() => onSelect(l)}
          >
            <span className="lang-badge" aria-hidden="true">{badge}</span>
            <span className="lang-name">{label}</span>
            <span className="lang-count">{counts[l]}</span>
          </button>
        );
      })}
    </div>
  );
}
