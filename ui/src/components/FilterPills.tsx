type FilterItem = { id: string; label: string };

type FilterPillsProps = {
  filters: FilterItem[];
  active: string;
  onSelect: (id: string) => void;
  selectedCount: number;
  batchBusy: boolean;
  onApproveSelected: () => void;
};

export function FilterPills({
  filters,
  active,
  onSelect,
  selectedCount,
  batchBusy,
  onApproveSelected,
}: FilterPillsProps) {
  return (
    <div className="filters-bar">
      <nav className="filter-pills" aria-label="Filter cards by status">
        {filters.map((f) => {
          const isActive = f.id === active;
          const isFlagged = f.id === "flagged";
          return (
            <button
              key={f.id}
              type="button"
              aria-pressed={isActive}
              className={
                "filter-pill" +
                (isActive ? " active" : "") +
                (isFlagged ? " flagged" : "")
              }
              onClick={() => onSelect(f.id)}
            >
              {isFlagged && <span className="status-dot down" aria-hidden="true" />}
              <span>{f.label}</span>
            </button>
          );
        })}
      </nav>

      {selectedCount > 0 && (
        <div className="approve-selected-wrap">
          <button
            type="button"
            className="pill-btn primary"
            disabled={batchBusy}
            onClick={onApproveSelected}
          >
            Approve selected ({selectedCount})
          </button>
        </div>
      )}
    </div>
  );
}
