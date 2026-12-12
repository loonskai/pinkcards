import { useState } from "react";
import { api, Card, Job, JobStart } from "./api";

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

  const jobKind = activeJob?.kind ?? null;
  const busy = localBusy || !!activeJob;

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

  const save = () => guard(async () => { onChange(await api.edit(card.id, draft)); setDraft({}); setEditing(false); });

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
    setLocalBusy(true); setNotesMsg("");
    try {
      const { anki, ...updated } = await api.resendToAnki(card.id);
      onChange(updated as Card);
      setNotesMsg(anki.updated ? `Anki note updated (notes${anki.audio ? " + audio" : ""}).`
        : `Anki note NOT updated: ${anki.error ?? anki.reason ?? "unknown"}`);
    } catch (e) { setNotesMsg(String(e)); }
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
  const play = () => { if (audioSrc) void new Audio(audioSrc).play(); };
  const audioSrc = card.audio_url ? `${card.audio_url}?v=${card.audio_text_hash ?? ""}` : null;
  const canRegenAudio = card.audio_enabled && ["approved", "failed", "sent", "exported"].includes(card.status) && !!card.text && valid;

  return (
    <div className={"card " + card.status}>
      <div className="card-head">
        {card.status === "generated" && <input type="checkbox" checked={selected} onChange={onToggle} disabled={!valid} />}
        <span className="badge">{card.kind}</span>
        {card.language_confidence === "low" && <span className="badge warn">low confidence: {card.language_reason}</span>}
        {card.details_stale && <span className="badge warn" title="the sentence was edited after the notes were generated">notes are stale — sentence changed</span>}
        {card.already_known === 1 && <span className="badge warn">already known</span>}
        {card.status === "failed" && <span className="badge bad">failed</span>}
        <span className="muted">{card.deck ?? "no deck"} · #{card.id}</span>
        {activeJob && (
          <span className="card-job">
            <span className="spinner" />
            <span>{activeJob.phase || activeJob.kind}…</span>
            {activeJob.cancellable && (
              <button
                type="button"
                className="danger small-btn"
                disabled={activeJob.cancel_requested}
                onClick={() => onCancelJob(activeJob.id)}
              >
                {activeJob.cancel_requested ? "Cancelling…" : "Cancel"}
              </button>
            )}
          </span>
        )}
      </div>

      {card.error && <div className="errors">{card.error}</div>}
      {card.audio_error && <div className="errors">Audio: {card.audio_error}</div>}
      {live.length > 0 && <div className="errors">{live.join("; ")}</div>}

      {card.text && !editing && (
        <div className="preview" onClick={() => setFlip(!flip)} title="click to flip">
          <div dangerouslySetInnerHTML={{ __html: flip ? back(card.text) : front(card.text) }} />
          <div className="section" dangerouslySetInnerHTML={{ __html: card.translation ?? "" }} />
          {card.hint && <div className="section">{card.hint}</div>}
          {flip && card.note && <div className="section note" dangerouslySetInnerHTML={{ __html: card.note }} />}
          {flip && audioSrc && (
            <div className="section audio" onClick={(e) => e.stopPropagation()}>
              <button className="play" onClick={play} title="Play">▶ Play</button>
            </div>
          )}
        </div>
      )}
      {card.text && !editing && (
        <div className="reviewer muted">
          form: <b>{card.form_used}</b> ← {card.expression}{card.is_base_form ? " (base)" : ""} · meaning: {card.meaning_gloss_ru}
        </div>
      )}

      {editing && (
        <div className="edit">
          <label>Text<textarea value={c.text ?? ""} onChange={(e) => set("text", e.target.value)} /></label>
          <label>Expression (base form)<input value={c.expression ?? ""} onChange={(e) => set("expression", e.target.value)} /></label>
          <label>Form used<input value={c.form_used ?? ""} onChange={(e) => set("form_used", e.target.value)} /></label>
          <label className="inline"><input type="checkbox" checked={!!c.is_base_form} onChange={(e) => set("is_base_form", e.target.checked ? 1 : 0)} /> is base form</label>
          <label>Translation<textarea value={c.translation ?? ""} onChange={(e) => set("translation", e.target.value)} /></label>
          <label>HINT<input value={c.hint ?? ""} onChange={(e) => set("hint", e.target.value)} /></label>
          <div className="row">
            <label>Gender<select value={g.gender ?? ""} onChange={(e) => setG("gender", e.target.value)}>
              <option value="">–</option><option>m</option><option>f</option><option>n</option></select></label>
            <label>Article<select value={g.article ?? ""} onChange={(e) => setG("article", e.target.value)}>
              <option value="">–</option><option>le</option><option>la</option><option>l'</option></select></label>
            <label>Aspect pair<input value={g.aspect_pair ?? ""} onChange={(e) => setG("aspect_pair", e.target.value)} /></label>
          </div>
          <p className="muted">NOTE is rebuilt on save from base form / grammar.</p>
          <button className="primary" disabled={busy || clozeIssues(c.text ?? "").length > 0} onClick={save}>Save</button>
          <button onClick={() => { setEditing(false); setDraft({}); }}>Cancel</button>
        </div>
      )}

      {!editing && (audioSrc || canRegenAudio) && (
        <div className="audiobar">
          {audioSrc && !flip && <audio controls preload="none" src={audioSrc} />}
          {canRegenAudio && (
            <button disabled={busy} onClick={regenAudio}>
              {jobKind === "regenerate_audio" && <span className="spinner" />}
              {jobKind === "regenerate_audio" ? "Generating audio…" : "Regenerate audio"}
            </button>
          )}
          {audioMsg && <span className="muted">{audioMsg}</span>}
        </div>
      )}

      {!editing && (canRegenNotes || (delivered && !!card.text)) && (
        <div className="audiobar">
          {canRegenNotes && (
            <button disabled={busy} onClick={regenNotes}>
              {jobKind === "regenerate_details" && <span className="spinner" />}
              {jobKind === "regenerate_details" ? "Working…" : "Regenerate notes"}
            </button>
          )}
          {delivered && (
            <button disabled={busy} onClick={resend}
              title="Re-send NOTE and audio to the Anki note (no new LLM/TTS call)">Resend to Anki</button>
          )}
          {notesMsg && <span className="muted">{notesMsg}</span>}
        </div>
      )}

      <div className="actions">
        {card.status === "rejected" ? (
          <button disabled={busy} onClick={() => guard(async () => { await api.unreject(card.id); onReload(); })}>Un-reject</button>
        ) : (<>
          <button className="primary" disabled={busy || batchBusy || !valid || card.status === "approved"} onClick={approveOne}>Approve</button>
          <button disabled={busy} onClick={() => setEditing(!editing)}>Edit</button>
          <input className="small" placeholder="regenerate instruction (optional)" value={regen} onChange={(e) => setRegen(e.target.value)} />
          <button disabled={busy} onClick={() => replaceJob(api.regenerate(card.id, regen))}>
            {jobKind === "regenerate" && <span className="spinner" />}Regenerate
          </button>
          <select value={lang} onChange={(e) => setLang(e.target.value)}>
            <option value="">language…</option><option>pl</option><option>fr</option><option>en</option></select>
          <button disabled={busy || !lang} onClick={() => replaceJob(api.language(card.id, lang))}>
            {jobKind === "change_language" && <span className="spinner" />}Change language
          </button>
          <button disabled={busy || !card.expression} onClick={() => reloadJob(api.anotherMeaning(card.id))}>
            {jobKind === "another_meaning" && <span className="spinner" />}Another meaning
          </button>
          <button disabled={busy || !card.expression} className={card.already_known ? "primary" : ""}
            onClick={() => reloadJob(api.newForm(card.id))}>
            {jobKind === "new_form" && <span className="spinner" />}Add new form
          </button>
          <button disabled={busy} className="danger" onClick={() => guard(async () => { await api.reject(card.id); onReload(); })}>Reject</button>
        </>)}
      </div>
    </div>
  );
}
