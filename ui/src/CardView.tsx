import { useState } from "react";
import { api, Card, Job, JobStart } from "./api";
import { IconChevronDown, IconPlay } from "./components/Icons";

const CLOZE = /\{\{c(\d+)::(.*?)\}\}/gs;
const front = (t: string) => t.replace(CLOZE, '<span class="cloze">[…]</span>');
const back = (t: string) => t.replace(CLOZE, '<span class="cloze shown">$2</span>');

function clozeIssues(t: string): string[] {
  const parts = [...t.matchAll(CLOZE)];
  const e: string[] = [];
  if (!parts.length) e.push("no {{c1::…}}");
  if (parts.some((p) => p[1] !== "1")) e.push("only c1 allowed");
  if (/\{\{|\}\}/.test(t.replace(CLOZE, ""))) e.push("unbalanced braces");
  return e;
}

const SECONDARY_JOB_KINDS = new Set(["regenerate", "change_language", "another_meaning", "new_form"]);

type Props = {
  card: Card;
  selected: boolean;
  activeJob: Job | null;
  batchBusy: boolean;
  onToggle: () => void;
  onChange: (c: Card) => void;
  onReload: () => void;
  onMsg: (m: string) => void;
  onStartJob: (p: Promise<JobStart>, onFinish?: (j: Job) => void) => Promise<Job | null>;
  onCancelJob: (id: string) => void;
};

export function CardView({
  card, selected, activeJob, batchBusy, onToggle, onChange, onReload, onMsg, onStartJob, onCancelJob,
}: Props) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState<Partial<Card>>({});
  const [flip, setFlip] = useState(false);
  const [regen, setRegen] = useState("");
  const [lang, setLang] = useState("");
  const [localBusy, setLocalBusy] = useState(false);
  const [audioMsg, setAudioMsg] = useState("");
  const [notesMsg, setNotesMsg] = useState("");
  const [moreOpen, setMoreOpen] = useState(false);

  const jobKind = activeJob?.kind ?? null;
  const busy = localBusy || !!activeJob;
  const showMore = moreOpen || (jobKind !== null && SECONDARY_JOB_KINDS.has(jobKind));

  const guard = async (fn: () => Promise<any>) => {
    setLocalBusy(true);
    try { await fn(); } catch (e) { onMsg(String(e)); }
    setLocalBusy(false);
  };

  const c = { ...card, ...draft } as Card;
  const live = editing ? clozeIssues(c.text ?? "") : card.validation_errors;
  const valid = card.validation_errors.length === 0;
  const set = (k: keyof Card, v: any) => setDraft((d) => ({ ...d, [k]: v }));
  const g = c.grammar ?? {};
  const setG = (k: string, v: string) => set("grammar", { ...g, [k]: v || null });

  const save = () => guard(async () => {
    onChange(await api.edit(card.id, draft));
    setDraft({});
    setEditing(false);
  });

  const runCardJob = async (startPromise: Promise<JobStart>, onFinish: (j: Job) => void) => {
    try {
      await onStartJob(startPromise, onFinish);
    } catch (e) {
      onMsg(String(e));
    }
  };

  const regenAudio = () => {
    setAudioMsg("");
    void runCardJob(api.regenerateAudio(card.id), (j) => {
      if (j.status === "cancelled") { setAudioMsg("Cancelled."); return; }
      if (j.status === "failed") { setAudioMsg(j.error ?? "Failed"); return; }
      const { anki, ...updated } = j.result;
      onChange(updated as Card);
      if (updated.audio_error) setAudioMsg("");
      else if (!["sent", "exported"].includes(card.status)) setAudioMsg("Audio regenerated.");
      else if (anki?.updated) setAudioMsg("Audio regenerated; Anki note updated.");
      else setAudioMsg(`Audio regenerated, but the Anki note was NOT updated: ${anki?.error ?? anki?.reason ?? "unknown"}`);
    });
  };

  const regenNotes = () => {
    setNotesMsg("");
    void runCardJob(api.regenerateDetails(card.id), (j) => {
      if (j.status === "cancelled") { setNotesMsg("Cancelled."); return; }
      if (j.status === "failed") { setNotesMsg(j.error ?? "Failed"); return; }
      const { anki, details_error, ...updated } = j.result;
      onChange(updated as Card);
      if (details_error) setNotesMsg(`Notes not regenerated: ${details_error}`);
      else if (!["sent", "exported"].includes(card.status)) setNotesMsg("Notes regenerated.");
      else if (anki?.updated) setNotesMsg("Notes regenerated; Anki note updated.");
      else setNotesMsg(`Notes regenerated, but the Anki note was NOT updated: ${anki?.error ?? anki?.reason ?? "unknown"}`);
    });
  };

  const resend = async () => {
    setLocalBusy(true);
    setNotesMsg("");
    try {
      const { anki, ...updated } = await api.resendToAnki(card.id);
      onChange(updated as Card);
      setNotesMsg(
        anki.updated
          ? `Anki note updated (notes${anki.audio ? " + audio" : ""}).`
          : `Anki note NOT updated: ${anki.error ?? anki.reason ?? "unknown"}`,
      );
    } catch (e) {
      setNotesMsg(String(e));
    }
    setLocalBusy(false);
  };

  const replaceJob = (startPromise: Promise<JobStart>) => {
    void runCardJob(startPromise, (j) => {
      if (j.status === "cancelled") { onMsg(`Card #${card.id}: cancelled.`); return; }
      if (j.status === "failed") { onMsg(`Card #${card.id} failed: ${j.error}`); return; }
      if (j.result) onChange(j.result as Card);
    });
  };

  const reloadJob = (startPromise: Promise<JobStart>) => {
    void runCardJob(startPromise, (j) => {
      if (j.status === "cancelled") { onMsg(`Card #${card.id}: cancelled.`); return; }
      if (j.status === "failed") { onMsg(`Card #${card.id} failed: ${j.error}`); return; }
      onReload();
    });
  };

  const approveOne = () => {
    void runCardJob(api.approve([card.id]), (j) => {
      if (j.status === "failed") onMsg(`Approve failed: ${j.error}`);
      else if (j.result?.refused && Object.keys(j.result.refused).length) onMsg(JSON.stringify(j.result.refused));
      onReload();
    });
  };

  const delivered = ["sent", "exported"].includes(card.status);
  const canRegenNotes = card.details_enabled && !!card.text && valid && card.status !== "rejected";
  const audioSrc = card.audio_url ? `${card.audio_url}?v=${card.audio_text_hash ?? ""}` : null;
  const play = () => { if (audioSrc) void new Audio(audioSrc).play(); };
  const canRegenAudio = card.audio_enabled && ["approved", "failed", "sent", "exported"].includes(card.status) && !!card.text && valid;

  return (
    <article className={"soft-card card-item status-" + card.status}>
      {/* Header */}
      <div className="card-head">
        <div className="card-head-left">
          {card.status === "generated" && (
            <label className="card-checkbox">
              <input
                type="checkbox"
                checked={selected}
                onChange={onToggle}
                disabled={!valid}
                aria-label={`Select card #${card.id}`}
              />
            </label>
          )}
          <span className="chip">{card.kind}</span>
          {card.language_confidence === "low" && (
            <span className="chip coral">low confidence: {card.language_reason}</span>
          )}
          {card.details_stale && (
            <span className="chip coral" title="the sentence was edited after the notes were generated">
              notes are stale — sentence changed
            </span>
          )}
          {card.already_known === 1 && (
            <span className="chip coral">already known</span>
          )}
          {card.status === "failed" && (
            <span className="chip coral strong">failed</span>
          )}
          {card.status === "approved" && (
            <span className="chip teal">approved</span>
          )}
        </div>

        <div className="card-head-right">
          <span className="card-meta">{card.deck ?? "no deck"} · #{card.id}</span>
          {activeJob && (
            <span className="card-job" aria-live="polite">
              <span className="spinner" />
              <span>{activeJob.phase || activeJob.kind}…</span>
              {activeJob.cancellable && (
                <button
                  type="button"
                  className="pill-btn destructive xs"
                  disabled={activeJob.cancel_requested}
                  onClick={() => onCancelJob(activeJob.id)}
                >
                  {activeJob.cancel_requested ? "Cancelling…" : "Cancel"}
                </button>
              )}
            </span>
          )}
        </div>
      </div>

      {/* Errors */}
      {card.error && <div className="error-row" role="alert">{card.error}</div>}
      {card.audio_error && <div className="error-row" role="alert">Audio: {card.audio_error}</div>}
      {live.length > 0 && <div className="error-row" role="alert">{live.join("; ")}</div>}

      {/* Preview */}
      {card.text && !editing && (
        <div className={"preview-box" + (flip ? " flipped" : "")}>
          <button
            type="button"
            className="preview-btn"
            aria-pressed={flip}
            onClick={() => setFlip(!flip)}
            title="Click or press Enter to flip"
          >
            <span className="preview-side-tag">
              {flip ? "Back · click to hide" : "Front · click to reveal"}
            </span>
            <div
              className="preview-sentence"
              lang={card.language ?? undefined}
              dangerouslySetInnerHTML={{ __html: flip ? back(card.text) : front(card.text) }}
            />
            {card.translation && (
              <div
                className="preview-translation"
                dangerouslySetInnerHTML={{ __html: card.translation }}
              />
            )}
            {card.hint && <div className="preview-hint">{card.hint}</div>}
            {flip && card.note && (
              <div
                className="preview-note"
                dangerouslySetInnerHTML={{ __html: card.note }}
              />
            )}
          </button>

          {flip && audioSrc && (
            <div className="preview-audio">
              <button type="button" className="pill-btn secondary small" onClick={play} title="Play">
                <IconPlay size={13} />
                <span>Play</span>
              </button>
            </div>
          )}
        </div>
      )}

      {/* Reviewer line */}
      {card.text && !editing && (
        <div className="reviewer-row">
          <span className="reviewer-item">
            <span className="muted">form:</span> <strong>{card.form_used}</strong> ← {card.expression}
            {card.is_base_form ? " (base)" : ""}
          </span>
          {card.meaning_gloss_ru && (
            <span className="reviewer-item">
              <span className="muted">· meaning:</span> {card.meaning_gloss_ru}
            </span>
          )}
        </div>
      )}

      {/* Edit mode */}
      {editing && (
        <div className="edit-panel">
          <label className="field">
            <span className="field-label">Text</span>
            <textarea
              className="soft-input"
              rows={3}
              value={c.text ?? ""}
              onChange={(e) => set("text", e.target.value)}
            />
          </label>

          <div className="edit-grid-2">
            <label className="field">
              <span className="field-label">Expression (base form)</span>
              <input
                className="soft-input"
                value={c.expression ?? ""}
                onChange={(e) => set("expression", e.target.value)}
              />
            </label>
            <label className="field">
              <span className="field-label">Form used</span>
              <input
                className="soft-input"
                value={c.form_used ?? ""}
                onChange={(e) => set("form_used", e.target.value)}
              />
            </label>
          </div>

          <label className="checkbox-inline">
            <input
              type="checkbox"
              checked={!!c.is_base_form}
              onChange={(e) => set("is_base_form", e.target.checked ? 1 : 0)}
            />
            <span>is base form</span>
          </label>

          <label className="field">
            <span className="field-label">Translation</span>
            <textarea
              className="soft-input"
              rows={2}
              value={c.translation ?? ""}
              onChange={(e) => set("translation", e.target.value)}
            />
          </label>

          <label className="field">
            <span className="field-label">HINT</span>
            <input
              className="soft-input"
              value={c.hint ?? ""}
              onChange={(e) => set("hint", e.target.value)}
            />
          </label>

          <div className="edit-grid-3">
            <label className="field">
              <span className="field-label">Gender</span>
              <select className="soft-input" value={g.gender ?? ""} onChange={(e) => setG("gender", e.target.value)}>
                <option value="">–</option>
                <option value="m">m</option>
                <option value="f">f</option>
                <option value="n">n</option>
              </select>
            </label>
            <label className="field">
              <span className="field-label">Article</span>
              <select className="soft-input" value={g.article ?? ""} onChange={(e) => setG("article", e.target.value)}>
                <option value="">–</option>
                <option value="le">le</option>
                <option value="la">la</option>
                <option value="l'">l'</option>
              </select>
            </label>
            <label className="field">
              <span className="field-label">Aspect pair</span>
              <input
                className="soft-input"
                value={g.aspect_pair ?? ""}
                onChange={(e) => setG("aspect_pair", e.target.value)}
              />
            </label>
          </div>

          <p className="muted edit-note">NOTE is rebuilt on save from base form / grammar.</p>

          <div className="edit-actions">
            <button
              type="button"
              className="pill-btn primary"
              disabled={busy || clozeIssues(c.text ?? "").length > 0}
              onClick={save}
            >
              Save
            </button>
            <button
              type="button"
              className="pill-btn secondary"
              onClick={() => { setEditing(false); setDraft({}); }}
            >
              Cancel
            </button>
          </div>
        </div>
      )}

      {/* Audio row */}
      {!editing && (audioSrc || canRegenAudio) && (
        <div className="card-subrow">
          {audioSrc && !flip && (
            <audio className="soft-audio" controls preload="none" src={audioSrc} />
          )}
          {canRegenAudio && (
            <button type="button" className="pill-btn secondary small" disabled={busy} onClick={regenAudio}>
              {jobKind === "regenerate_audio" && <span className="spinner" />}
              {jobKind === "regenerate_audio" ? "Generating audio…" : "Regenerate audio"}
            </button>
          )}
          {audioMsg && <span className="subrow-msg">{audioMsg}</span>}
        </div>
      )}

      {/* Notes row */}
      {!editing && (canRegenNotes || (delivered && !!card.text)) && (
        <div className="card-subrow">
          {canRegenNotes && (
            <button type="button" className="pill-btn secondary small" disabled={busy} onClick={regenNotes}>
              {jobKind === "regenerate_details" && <span className="spinner" />}
              {jobKind === "regenerate_details" ? "Working…" : "Regenerate notes"}
            </button>
          )}
          {delivered && (
            <button
              type="button"
              className="pill-btn secondary small"
              disabled={busy}
              onClick={resend}
              title="Re-send NOTE and audio to the Anki note (no new LLM/TTS call)"
            >
              Resend to Anki
            </button>
          )}
          {notesMsg && <span className="subrow-msg">{notesMsg}</span>}
        </div>
      )}

      {/* Actions */}
      <div className="card-actions">
        {card.status === "rejected" ? (
          <button
            type="button"
            className="pill-btn secondary"
            disabled={busy}
            onClick={() => guard(async () => { await api.unreject(card.id); onReload(); })}
          >
            Un-reject
          </button>
        ) : (
          <>
            <div className="card-actions-main">
              <button
                type="button"
                className="pill-btn primary"
                disabled={busy || batchBusy || !valid || card.status === "approved"}
                onClick={approveOne}
              >
                Approve
              </button>

              {card.already_known === 1 && (
                <button
                  type="button"
                  className="pill-btn primary"
                  disabled={busy || !card.expression}
                  onClick={() => reloadJob(api.newForm(card.id))}
                >
                  {jobKind === "new_form" && <span className="spinner spinner-light" />}
                  Add new form
                </button>
              )}

              <button
                type="button"
                className="pill-btn secondary"
                disabled={busy}
                onClick={() => setEditing(!editing)}
              >
                {editing ? "Close edit" : "Edit"}
              </button>

              <button
                type="button"
                className={"pill-btn secondary more-toggle" + (showMore ? " open" : "")}
                aria-expanded={showMore}
                onClick={() => setMoreOpen((v) => !v)}
              >
                <span>More</span>
                <IconChevronDown size={15} />
              </button>

              <button
                type="button"
                className="pill-btn destructive"
                disabled={busy}
                onClick={() => guard(async () => { await api.reject(card.id); onReload(); })}
              >
                Reject
              </button>
            </div>

            {showMore && (
              <div className="card-more-panel">
                <div className="more-group">
                  <input
                    className="soft-input compact"
                    placeholder="regenerate instruction (optional)"
                    aria-label="Regenerate instruction (optional)"
                    value={regen}
                    onChange={(e) => setRegen(e.target.value)}
                  />
                  <button
                    type="button"
                    className="pill-btn secondary small"
                    disabled={busy}
                    onClick={() => replaceJob(api.regenerate(card.id, regen))}
                  >
                    {jobKind === "regenerate" && <span className="spinner" />}
                    Regenerate
                  </button>
                </div>

                <div className="more-group">
                  <select
                    className="soft-input compact"
                    aria-label="Target language"
                    value={lang}
                    onChange={(e) => setLang(e.target.value)}
                  >
                    <option value="">language…</option>
                    <option value="pl">pl</option>
                    <option value="fr">fr</option>
                    <option value="en">en</option>
                  </select>
                  <button
                    type="button"
                    className="pill-btn secondary small"
                    disabled={busy || !lang}
                    onClick={() => replaceJob(api.language(card.id, lang))}
                  >
                    {jobKind === "change_language" && <span className="spinner" />}
                    Change language
                  </button>
                </div>

                <div className="more-group">
                  <button
                    type="button"
                    className="pill-btn secondary small"
                    disabled={busy || !card.expression}
                    onClick={() => reloadJob(api.anotherMeaning(card.id))}
                  >
                    {jobKind === "another_meaning" && <span className="spinner" />}
                    Another meaning
                  </button>

                  {card.already_known !== 1 && (
                    <button
                      type="button"
                      className="pill-btn secondary small"
                      disabled={busy || !card.expression}
                      onClick={() => reloadJob(api.newForm(card.id))}
                    >
                      {jobKind === "new_form" && <span className="spinner" />}
                      Add new form
                    </button>
                  )}
                </div>
              </div>
            )}
          </>
        )}
      </div>
    </article>
  );
}
