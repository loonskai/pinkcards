import iconNight from "../assets/brand/icon-night.svg";
import { Status } from "../api";
import { IconCards, IconSettings } from "./Icons";

type View = "cards" | "settings";

type SidebarProps = {
  view: View;
  onSelectView: (v: View) => void;
  status: Status | null;
};

export function Sidebar({ view, onSelectView, status }: SidebarProps) {
  const checks = status ? Object.entries(status.checks) : [];

  return (
    <>
      {/* Desktop sidebar */}
      <aside className="shell-sidebar" aria-label="Navigation and sources">
        <div className="brand-lockup">
          <img src={iconNight} alt="" className="brand-icon" />
          <span className="brand-wordmark">wowcabulary</span>
        </div>

        <nav className="sidebar-nav" aria-label="Main">
          <button
            type="button"
            className={"nav-pill" + (view === "cards" ? " active" : "")}
            aria-current={view === "cards" ? "page" : undefined}
            onClick={() => onSelectView("cards")}
          >
            <IconCards />
            <span>Cards</span>
          </button>
          <button
            type="button"
            className={"nav-pill" + (view === "settings" ? " active" : "")}
            aria-current={view === "settings" ? "page" : undefined}
            onClick={() => onSelectView("settings")}
          >
            <IconSettings />
            <span>Settings</span>
          </button>
        </nav>

        <section className="sources-block" aria-labelledby="sources-heading">
          <h2 id="sources-heading" className="sources-heading">Sources</h2>
          <div className="sources-list">
            {checks.length === 0 ? (
              <div className="source-row">
                <span className="status-dot muted" aria-hidden="true" />
                <span className="source-copy">
                  <span className="source-name">Checking services…</span>
                </span>
              </div>
            ) : (
              checks.map(([key, check]) => (
                <div
                  key={key}
                  className={"source-row " + (check.ok ? "ok" : "down")}
                  title={check.message}
                >
                  <span className={"status-dot " + (check.ok ? "ok" : "down")} aria-hidden="true" />
                  <span className="source-copy">
                    <span className="source-name">{check.label}</span>
                    <span className="source-msg">{check.ok ? (check.message || "Connected") : (check.message || "Down")}</span>
                  </span>
                </div>
              ))
            )}
          </div>
        </section>
      </aside>

      {/* Phone header + compact sources strip (<= 720px) */}
      <header className="phone-header">
        <div className="phone-header-top">
          <div className="brand-lockup">
            <img src={iconNight} alt="" className="brand-icon phone" />
            <span className="brand-wordmark">wowcabulary</span>
          </div>
        </div>
        {checks.length > 0 && (
          <div className="phone-sources" aria-label="Service status">
            {checks.map(([key, check]) => (
              <span
                key={key}
                className={"source-pill " + (check.ok ? "ok" : "down")}
                title={check.message}
              >
                <span className={"status-dot " + (check.ok ? "ok" : "down")} aria-hidden="true" />
                <span>{check.label}</span>
              </span>
            ))}
          </div>
        )}
      </header>

      {/* Phone floating bottom nav (<= 720px) */}
      <nav className="phone-bottom-nav" aria-label="Main">
        <button
          type="button"
          className={"phone-nav-btn" + (view === "cards" ? " active" : "")}
          aria-current={view === "cards" ? "page" : undefined}
          onClick={() => onSelectView("cards")}
        >
          <IconCards />
          <span>Cards</span>
        </button>
        <button
          type="button"
          className={"phone-nav-btn" + (view === "settings" ? " active" : "")}
          aria-current={view === "settings" ? "page" : undefined}
          onClick={() => onSelectView("settings")}
        >
          <IconSettings />
          <span>Settings</span>
        </button>
      </nav>
    </>
  );
}
