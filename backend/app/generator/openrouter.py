from __future__ import annotations

import json
import time

import httpx
from pydantic import ValidationError

from ..config import Settings
from ..models import Details, GeneratedCard
from ..user_settings import UserSettings
from .base import GenerationError, GenerationRequest, Generator
from .prompt import build_details_prompt, build_user_prompt
from .schema import CARD_JSON_SCHEMA, DETAILS_JSON_SCHEMA
from .validate import validate_card

URL = "https://openrouter.ai/api/v1/chat/completions"
MODELS_URL = "https://openrouter.ai/api/v1/models"


class OpenRouterGenerator(Generator):
    def __init__(self, settings: Settings, client: httpx.Client | None = None, sleep=time.sleep,
                 user_settings: UserSettings | None = None):
        self.s = settings
        self.us = user_settings or UserSettings(settings)
        self.client = client or httpx.Client(timeout=120)
        self._sleep = sleep

    @property
    def model(self) -> str:  # type: ignore[override]
        return self.us.generator_model

    @property
    def prompt_version(self) -> str:  # type: ignore[override]
        return self.us.prompt_version

    @property
    def _headers(self):
        return {"Authorization": f"Bearer {self.s.openrouter_api_key}", "Content-Type": "application/json"}

    def health(self) -> tuple[bool, str]:
        if not self.s.openrouter_api_key:
            return False, "OPENROUTER_API_KEY not set"
        try:
            r = self.client.get("https://openrouter.ai/api/v1/auth/key", headers=self._headers)
            return (r.status_code == 200, "ok" if r.status_code == 200 else f"HTTP {r.status_code}")
        except httpx.HTTPError as e:
            return False, str(e)

    def validate_model(self, model_id: str) -> None:
        """Verify that `model_id` exists on OpenRouter and supports structured outputs."""
        if not self.s.openrouter_api_key:
            raise ValueError("OPENROUTER_API_KEY not set; cannot validate model")
        try:
            r = self.client.get(MODELS_URL, headers=self._headers)
            r.raise_for_status()
            models = r.json().get("data") or []
        except (httpx.HTTPError, ValueError) as e:
            raise ValueError(f"Could not reach OpenRouter models API: {e}") from e
        found = next((m for m in models if m.get("id") == model_id), None)
        if not found:
            raise ValueError(f"Model {model_id!r} was not found on OpenRouter")
        params = found.get("supported_parameters") or []
        if "structured_outputs" not in params:
            raise ValueError(f"Model {model_id!r} does not support structured outputs")

    def _call(self, messages: list[dict], schema: dict = CARD_JSON_SCHEMA, *, model: str | None = None) -> str:
        mdl = model or self.model
        body = {
            "model": mdl,
            "messages": messages,
            "response_format": {"type": "json_schema", "json_schema": schema},
            "provider": {"require_parameters": True},
        }
        last: Exception | None = None
        for attempt in range(4):  # retry network / 5xx with backoff
            try:
                r = self.client.post(URL, json=body, headers=self._headers)
                if r.status_code >= 500 or r.status_code == 429:
                    raise httpx.HTTPStatusError("retryable", request=r.request, response=r)
                r.raise_for_status()
                return r.json()["choices"][0]["message"]["content"]
            except (httpx.TransportError, httpx.HTTPStatusError) as e:
                last = e
                if isinstance(e, httpx.HTTPStatusError) and e.response.status_code < 500 \
                        and e.response.status_code != 429:
                    break
                self._sleep(2 ** attempt)
        raise GenerationError(f"OpenRouter request failed: {self._describe(last)} (model {mdl})")

    @staticmethod
    def _describe(e: Exception | None) -> str:
        if isinstance(e, httpx.HTTPStatusError):
            try:
                msg = e.response.json()["error"]["message"]
            except Exception:  # noqa: BLE001
                msg = e.response.text[:300]
            return f"HTTP {e.response.status_code}: {msg}"
        return str(e)

    def generate(self, req: GenerationRequest, *, us: UserSettings | None = None) -> GeneratedCard:
        u = us or self.us
        messages = [{"role": "system", "content": u.card_system_prompt},
                    {"role": "user", "content": build_user_prompt(req)}]
        error = ""
        for attempt in range(2):  # schema/validation failure = one automatic retry
            msgs = messages if not error else messages + [
                {"role": "user", "content": f"Your previous answer was invalid: {error}. Fix it and answer again."}]
            raw = self._call(msgs, model=u.generator_model)
            try:
                card = GeneratedCard.model_validate(json.loads(raw))
            except (json.JSONDecodeError, ValidationError) as e:
                error = f"schema error: {e}"
                continue
            errs = validate_card(card.model_dump())
            if not errs:
                return card
            error = "; ".join(errs)
        raise GenerationError(error)

    def generate_details(self, card: dict, *, us: UserSettings | None = None) -> Details | None:
        """Separate small call: annotate the card's final sentence. Same retries as `generate`."""
        u = us or self.us
        messages = [{"role": "system", "content": u.details_system_prompt},
                    {"role": "user", "content": build_details_prompt(card)}]
        error = ""
        for attempt in range(2):
            msgs = messages if not error else messages + [
                {"role": "user", "content": f"Your previous answer was invalid: {error}. Fix it and answer again."}]
            raw = self._call(msgs, DETAILS_JSON_SCHEMA, model=u.generator_model)
            try:
                d = Details.model_validate(json.loads(raw))
            except (json.JSONDecodeError, ValidationError) as e:
                error = f"schema error: {e}"
                continue
            return None if d.is_empty() else d
        raise GenerationError(error)
