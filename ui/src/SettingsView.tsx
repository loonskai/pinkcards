import { useCallback, useEffect, useState } from "react";
import { AnkiDecks, api, Job, JobStart, SettingsPayload, TtsVoices } from "./api";

type Props = {
  sampleJob: Job | null;
  onStartJob: (p: Promise<JobStart>, onFinish?: (j: Job) => void) => Promise<Job | null>;
  onCancelJob: (id: string) => void;
  onChanged: () => void;
};

const LANG_LABELS: Record<string, string> = { en: "English (EN)", pl: "Polish (PL)", fr: "French (FR)" };

export function SettingsView({ sampleJob, onStartJob, onCancelJob, onChanged }: Props) {
  const [data, setData] = useState<SettingsPayload | null>(null);
  const [draft, setDraft] = useState<Record<string, any>>({});
  const [decks, setDecks] = useState<AnkiDecks | null>(null);
  const [voices, setVoices] = useState<TtsVoices | null>(null);
  const [saving, setSaving] = useState<string | null>(null);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [savedMsg, setSavedMsg] = useState<Record<string, string>>({});
  const [sampleUrls, setSampleUrls] = useState<Record<string, string>>({});
  const [sampleLang, setSampleLang] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    const [s, d, v] = await Promise.all([
      api.settings(),
      api.ankiDecks().catch((e) => ({ available: false, decks: [], reason: String(e) })),
      api.ttsVoices().catch((e) => ({ available: false, model: "", voices: [], reason: String(e) })),
    ]);
    setData(s);
    setDraft(s.values);
    setDecks(d);
    setVoices(v);
  }, []);

  useEffect(() => {
    loadAll().catch((e) => setErrors({ global: String(e) }));
  }, [loadAll]);

  const setVal = (key: string, value: any) => {
    setDraft((prev) => ({ ...prev, [key]: value }));
  };

  const isOverridden = (key: string) => !!data?.overridden.includes(key);
  const isDirty = (keys: string[]) => !!data && keys.some((k) => draft[k] !== data.values[k]);

  const saveSection = async (section: string, keys: string[]) => {
    setSaving(section);
    setErrors((e) => ({ ...e, [section]: "" }));
    setSavedMsg((m) => ({ ...m, [section]: "" }));
    try {
      const patch: Record<string, any> = {};
      for (const k of keys) patch[k] = draft[k];
      const updated = await api.saveSettings(patch);
      setData(updated);
      setDraft(updated.values);
      setSavedMsg((m) => ({ ...m, [section]: "Saved." }));
      if (keys.includes("tts.model")) {
        api.ttsVoices().then(setVoices).catch(() => { /* ignore */ });
      }
      onChanged();
    } catch (e) {
      setErrors((err) => ({ ...err, [section]: String(e) }));
    }
    setSaving(null);
  };

  const resetKey = async (section: string, key: string) => {
    setSaving(section);
    setErrors((e) => ({ ...e, [section]: "" }));
    setSavedMsg((m) => ({ ...m, [section]: "" }));
    try {
      const updated = await api.resetSetting(key);
      setData(updated);
      setDraft((prev) => ({ ...prev, [key]: updated.values[key] }));
      setSavedMsg((m) => ({ ...m, [section]: `Reset ${key} to default.` }));
      if (key === "tts.model") {
        api.ttsVoices().then(setVoices).catch(() => { /* ignore */ });
      }
      onChanged();
    } catch (e) {
      setErrors((err) => ({ ...err, [section]: String(e) }));
    }
    setSaving(null);
  };

  const playSample = async (lang: string) => {
    setErrors((e) => ({ ...e, [`lang_${lang}`]: "" }));
    setSampleLang(lang);
    try {
      await onStartJob(
        api.ttsSample({
          language: lang,
          voice: draft[`languages.${lang}.voice`] ?? "",
          instruction: draft[`languages.${lang}.voice_instruction`] ?? "",
        }),
        (job) => {
          setSampleLang(null);
          if (job.status === "done" && job.result?.url) {
            const url = `${job.result.url}?t=${Date.now()}`;
            setSampleUrls((prev) => ({ ...prev, [lang]: url }));
            void new Audio(url).play();
          } else if (job.status === "failed") {
            setErrors((e) => ({ ...e, [`lang_${lang}`]: job.error ?? "Sample generation failed" }));
          }
        },
      );
    } catch (e) {
      setSampleLang(null);
      setErrors((err) => ({ ...err, [`lang_${lang}`]: String(e) }));
    }
  };

  if (!data) {
    return (
      <div className="settings">
        {errors.global ? <div className="errors">{errors.global}</div> : <p className="muted">Loading settings…</p>}
      </div>
    );
  }

  const renderFieldHeader = (section: string, key: string, label: string) => (
    <div className="field-head">
      <span className="field-label">{label}</span>
      {isOverridden(key) && <span className="badge modified">modified</span>}
      {isOverridden(key) && (
        <button type="button" className="link-btn" disabled={!!saving} onClick={() => resetKey(section, key)}>
          Reset to default
        </button>
      )}
    </div>
  );

  const modelKeys = ["generator.model", "tts.model"];
  const promptKeys = ["prompts.card", "prompts.details_rules", "prompts.details"];

  return (
    <div className="settings">
      <p className="muted">
        User settings are saved in the database and apply live without restarting. Secrets (<code>.env</code>) and
        infrastructure paths stay in config files.
      </p>

      {/* Section 1: Languages */}
      <section className="settings-section">
        <h2>Languages</h2>
        <div className="lang-grid">
          {data.languages.map((lang) => {
            const sec = `lang_${lang}`;
            const keys = [
              `languages.${lang}.deck`,
              `languages.${lang}.details`,
              `languages.${lang}.audio`,
              `languages.${lang}.voice`,
              `languages.${lang}.voice_instruction`,
            ];
            const deckKey = keys[0];
            const detailsKey = keys[1];
            const audioKey = keys[2];
            const voiceKey = keys[3];
            const instrKey = keys[4];
            const currentDeck = draft[deckKey] ?? "";
            const deckOptions = decks?.available ? decks.decks : [];
            const deckInList = !currentDeck || deckOptions.includes(currentDeck);
            const voiceList = voices?.available ? voices.voices : [];
            const currentVoice = draft[voiceKey] ?? "";
            const voiceInList = !currentVoice || voiceList.includes(currentVoice);
            const isSamplingThis = !!sampleJob && sampleLang === lang;

            return (
              <div key={lang} className="card settings-card">
                <div className="settings-card-head">
                  <h3>{LANG_LABELS[lang] ?? lang.toUpperCase()}</h3>
                  <div className="settings-actions">
                    {savedMsg[sec] && <span className="muted">{savedMsg[sec]}</span>}
                    <button
                      className="primary"
                      disabled={saving === sec || !isDirty(keys)}
                      onClick={() => saveSection(sec, keys)}
                    >
                      {saving === sec ? "Saving…" : "Save"}
                    </button>
                  </div>
                </div>
                {errors[sec] && <div className="errors">{errors[sec]}</div>}

                {/* Deck */}
                <div className="setting-row">
                  {renderFieldHeader(sec, deckKey, "Deck mapping")}
                  <select
                    value={currentDeck}
                    disabled={!decks?.available || saving === sec}
                    title={!decks?.available ? (decks?.reason ?? "AnkiConnect unavailable") : ""}
                    onChange={(e) => setVal(deckKey, e.target.value || null)}
                  >
                    <option value="">None (unsupported)</option>
                    {!deckInList && <option value={currentDeck}>{currentDeck} (not found in Anki)</option>}
                    {deckOptions.map((d) => <option key={d} value={d}>{d}</option>)}
                  </select>
                  {!decks?.available && (
                    <span className="muted">AnkiConnect unavailable — showing current value ({currentDeck || "None"}).</span>
                  )}
                </div>

                {/* Details toggle */}
                <div className="setting-row">
                  {renderFieldHeader(sec, detailsKey, "Details (grammar & word notes)")}
                  <label className="toggle">
                    <input
                      type="checkbox"
                      checked={!!draft[detailsKey]}
                      onChange={(e) => setVal(detailsKey, e.target.checked)}
                    />
                    <span>{draft[detailsKey] ? "Enabled" : "Off"}</span>
                  </label>
                </div>

                {/* Audio toggle + Voice + Play sample */}
                <div className="setting-row">
                  {renderFieldHeader(sec, audioKey, "Audio (TTS)")}
                  <label className="toggle">
                    <input
                      type="checkbox"
                      checked={!!draft[audioKey]}
                      onChange={(e) => setVal(audioKey, e.target.checked)}
                    />
                    <span>{draft[audioKey] ? "Enabled" : "Off"}</span>
                  </label>
                </div>

                <div className="setting-row">
                  {renderFieldHeader(sec, voiceKey, "TTS voice")}
                  <div className="inline-row">
                    {voices?.available && voiceList.length > 0 ? (
                      <select
                        value={currentVoice}
                        disabled={saving === sec}
                        onChange={(e) => setVal(voiceKey, e.target.value)}
                      >
                        <option value="">— select voice —</option>
                        {!voiceInList && <option value={currentVoice}>{currentVoice}</option>}
                        {voiceList.map((v) => <option key={v} value={v}>{v}</option>)}
                      </select>
                    ) : (
                      <input
                        value={currentVoice}
                        placeholder="Voice name (e.g. Kore)"
                        title={voices?.reason ?? ""}
                        onChange={(e) => setVal(voiceKey, e.target.value)}
                      />
                    )}
                    <button
                      type="button"
                      disabled={!!sampleJob || !currentVoice || !data.values["tts.model"]}
                      title={!data.values["tts.model"] ? "Configure tts.model first" : !currentVoice ? "Select a voice first" : ""}
                      onClick={() => playSample(lang)}
                    >
                      {isSamplingThis && <span className="spinner" />}
                      {isSamplingThis ? "Generating…" : "▶ Play sample"}
                    </button>
                    {isSamplingThis && sampleJob && (
                      <button type="button" className="danger" onClick={() => onCancelJob(sampleJob.id)}>Cancel</button>
                    )}
                  </div>
                  {sampleUrls[lang] && <audio controls src={sampleUrls[lang]} className="sample-audio" />}
                </div>

                <div className="setting-row">
                  {renderFieldHeader(sec, instrKey, "Voice instruction")}
                  <input
                    value={draft[instrKey] ?? ""}
                    placeholder="Optional style direction (e.g. Read slowly and clearly, Parisian accent)"
                    onChange={(e) => setVal(instrKey, e.target.value)}
                  />
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Section 2: Models */}
      <section className="settings-section">
        <div className="card settings-card">
          <div className="settings-card-head">
            <h2>Models</h2>
            <div className="settings-actions">
              {savedMsg.models && <span className="muted">{savedMsg.models}</span>}
              <button
                className="primary"
                disabled={saving === "models" || !isDirty(modelKeys)}
                onClick={() => saveSection("models", modelKeys)}
              >
                {saving === "models" ? "Validating & saving…" : "Save models"}
              </button>
            </div>
          </div>
          {errors.models && <div className="errors">{errors.models}</div>}

          <div className="setting-row">
            {renderFieldHeader("models", "generator.model", "Generator model (OpenRouter ID with structured outputs)")}
            <input
              value={draft["generator.model"] ?? ""}
              onChange={(e) => setVal("generator.model", e.target.value)}
              placeholder="e.g. anthropic/claude-opus-4.8"
            />
          </div>

          <div className="setting-row">
            {renderFieldHeader("models", "tts.model", "TTS model (OpenRouter speech model ID)")}
            <input
              value={draft["tts.model"] ?? ""}
              onChange={(e) => setVal("tts.model", e.target.value)}
              placeholder="e.g. google/gemini-3.8-flash-tts"
            />
          </div>
        </div>
      </section>

      {/* Section 3: Prompts */}
      <section className="settings-section">
        <div className="card settings-card">
          <div className="settings-card-head">
            <h2>Prompts</h2>
            <div className="settings-actions">
              {savedMsg.prompts && <span className="muted">{savedMsg.prompts}</span>}
              <button
                className="primary"
                disabled={saving === "prompts" || !isDirty(promptKeys)}
                onClick={() => saveSection("prompts", promptKeys)}
              >
                {saving === "prompts" ? "Saving…" : "Save prompts"}
              </button>
            </div>
          </div>
          <p className="muted">
            Changes affect only future generations — existing cards are not regenerated automatically.
            The JSON output schema and user-message builders are code and cannot be edited here.
            Keep <code>{"{details_rules}"}</code> where you want the details rules inserted.
          </p>
          {errors.prompts && <div className="errors">{errors.prompts}</div>}

          <div className="setting-row">
            {renderFieldHeader("prompts", "prompts.card", "Card system prompt")}
            <textarea
              className="prompt-area"
              rows={14}
              value={draft["prompts.card"] ?? ""}
              onChange={(e) => setVal("prompts.card", e.target.value)}
            />
          </div>

          <div className="setting-row">
            {renderFieldHeader("prompts", "prompts.details_rules", "Details rules (inserted into both prompts)")}
            <textarea
              className="prompt-area"
              rows={8}
              value={draft["prompts.details_rules"] ?? ""}
              onChange={(e) => setVal("prompts.details_rules", e.target.value)}
            />
          </div>

          <div className="setting-row">
            {renderFieldHeader("prompts", "prompts.details", "Notes (Regenerate notes) system prompt")}
            <textarea
              className="prompt-area"
              rows={8}
              value={draft["prompts.details"] ?? ""}
              onChange={(e) => setVal("prompts.details", e.target.value)}
            />
          </div>
        </div>
      </section>
    </div>
  );
}
