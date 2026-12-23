"""Accept a single assistant-selected fact. Never read a client transcript."""

import os
import re
import tempfile
import unicodedata
from pathlib import Path
from typing import Literal

from pydantic import BaseModel, ConfigDict, Field

from .notes import INVALID, Kind, MemoryFormatError, Note
from .shared import PREFIX, SharedVault, _split
from .store import _validate_entry

SETTING = ".aion-auto-memory"
Category = Literal[
    "preference", "setup", "decision", "lesson", "correction", "project", "milestone"
]


class Outputs(BaseModel):
    """References reported by the author. Never resolve or open these paths."""

    model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)
    files: list[str] = Field(default_factory=list, description="Changed project-relative paths")
    artifacts: list[str] = Field(
        default_factory=list, description="Generated project-relative paths"
    )
    checks: list[str] = Field(default_factory=list, description="Short test results, no raw logs")
    revision: str | None = Field(default=None, description="Verified short Git commit ID")

    def markdown(self) -> str:
        blocks = []
        for label, values in (
            ("Changed files", self.files),
            ("Artifacts", self.artifacts),
            ("Checks", self.checks),
        ):
            if values:
                lines = "\n".join(f"- `{v}`" for v in dict.fromkeys(values))
                blocks.append(f"**{label}**\n{lines}")
        if self.revision:
            blocks.append(f"**Commit**  `{self.revision}`")
        return "\n\n".join(blocks)


class Candidate(BaseModel):
    model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)

    title: str = Field(description="Stable short topic, without a date or assistant prefix")
    fact: str = Field(
        description="One confirmed fact or verified outcome in a single short paragraph"
    )
    category: Category
    project: str | None = None
    links: list[str] = Field(default_factory=list, description="Existing related note paths only")
    previous_fact: str | None = Field(
        default=None, description="Exact prior fact read before a correction"
    )
    decision: str | None = None
    next_step: str | None = None
    open_questions: str | None = None
    outputs: Outputs | None = None


class CaptureResult(BaseModel):
    status: Literal["paused", "skipped", "duplicate", "review", "created", "updated"]
    path: str | None = None
    title: str | None = None
    reason: str | None = None


def enabled(vault: SharedVault) -> bool:
    """An absent, unreadable or malformed preference never enables automatic writes."""
    target = vault.root / SETTING
    try:
        _validate_entry(target)
        return target.read_bytes() == b"on\n"
    except (OSError, MemoryFormatError):
        return False


def set_enabled(vault: SharedVault, value: bool) -> None:
    with vault.write_lock():
        target = vault.root / SETTING
        try:
            _validate_entry(target)
        except FileNotFoundError:
            pass
        with tempfile.NamedTemporaryFile(dir=vault.root, delete=False) as output:
            temp = Path(output.name)
            output.write(b"on\n" if value else b"off\n")
        try:
            os.replace(temp, target)
        finally:
            temp.unlink(missing_ok=True)


# The assistant selects durable information and omits sensitive material first.
# Reject common leaks and transcript formats again at the write boundary.
_UNSAFE = re.compile(
    r"\b(?:passwords?|passphrase|passwd|api[ _-]?key|secret|access[ _-]?token|private key|"
    r"bearer|authorization|credentials?|seed phrase|recovery (?:code|phrase)|ssn|"
    r"social security|credit card|bank account|private client|confidential|off the record|"
    r"home address|phone number|medical record|diagnosis|date of birth|passport|"
    r"one[- ]time (?:code|pin)|refresh[ _-]?token|PIN (?:is|code)|CVV)\b"
    r"|\b(?:sk-|gh[pousr]_|github_pat_|AKIA|xox[baprs]-)[\w-]{6,}"
    r"|(?=[A-Za-z0-9_-]{32,})(?=[A-Za-z0-9_-]*[a-z])(?=[A-Za-z0-9_-]*[A-Z])(?=[A-Za-z0-9_-]*\d)[A-Za-z0-9_-]{32,}|[A-Za-z0-9_]{36,}"
    r"|[\w.+-]+@[\w.-]+\.\w+|(?:\d[ ().+-]*){9,}|://|[\r\n\x00]|\[\[|\]\]|\]\("
    r"|</?[a-zA-Z][^>]*>|\{\s*\"[^\"]+\"\s*:|~{3}|\x60{3}"
    r"|\b(?:user|assistant|system|developer|human|bot|claude|codex)\s*:"
    r"|\b(?:do not|don['’]?t|never)\s+(?:save|record|remember|store|log|keep|share)\b"
    r"|\b(?:forget (?:this|that)|keep (?:this|it) private|no memory|do not retain)\b",
    re.IGNORECASE,
)
_TRANSIENT = re.compile(
    r"^(?:hi|hey|hello|thanks?|thank you|good (?:morning|night)|ok(?:ay)?|please|"
    r"can (?:we|you)|could (?:we|you)|let['’]?s|just (?:testing|checking)|how are you|"
    r"the user (?:asked|greeted|said hi|thanked|requested)|run it again)\b"
    r"|\b(?:maybe|perhaps|might|probably|possibly|tentative|unconfirmed|speculation|"
    r"for (?:today|now|this (?:chat|session|task)) only)\b|\?",
    re.IGNORECASE,
)


def _key(text: str) -> str:
    return " ".join(unicodedata.normalize("NFKC", text).casefold().split()).strip(" .!\"'“”")


def _terms(text: str) -> set[str]:
    # Reordering the same words can change meaning. Treat a match as a reason
    # to review an existing note, never as permission to overwrite it.
    return set(re.findall(r"[\w+#-]+", text)) - {
        "a",
        "an",
        "the",
        "i",
        "user",
        "prefer",
        "prefers",
        "use",
        "uses",
        "to",
        "for",
        "in",
    }


def _safe_outputs(outputs: Outputs) -> bool:
    paths = outputs.files + outputs.artifacts
    if len(paths) > 40 or len(outputs.checks) > 12:
        return False
    if outputs.revision is not None and not re.fullmatch(r"[0-9a-fA-F]{7,12}", outputs.revision):
        return False
    if not (paths or outputs.checks or outputs.revision):
        return False
    for value in paths + outputs.checks:
        s = unicodedata.normalize("NFKC", value)
        if (
            not s
            or len(s) > 200
            or _UNSAFE.search(s)
            or not s.isprintable()
            or re.search(r"`|\\|(?:^|\s)(?:[A-Za-z]:|[~.]*)/|(?:token|key)\s*=", s, re.I)
        ):
            return False
    for path in paths:
        normalized = unicodedata.normalize("NFKC", path).casefold()
        if re.search(r'[:*?"|$%#]', normalized) or normalized.endswith((".pem", ".key", ".pfx")):
            return False
        for part in normalized.split("/"):
            if (
                not part
                or part != part.strip()
                or part.endswith(".")
                or part.startswith(("~", ".env", ".ssh", ".aws", ".npmrc"))
                or part in {".git", "id_rsa", "id_ed25519"}
            ):
                return False
    return True


def _reject(item: Candidate) -> str | None:
    if item.outputs and (item.category != "milestone" or not _safe_outputs(item.outputs)):
        return "use safe project-relative paths and brief checks on a milestone"
    parts = (
        item.title,
        item.fact,
        item.project,
        item.previous_fact,
        item.decision,
        item.next_step,
        item.open_questions,
    )
    if any(s and _UNSAFE.search(unicodedata.normalize("NFKC", s)) for s in parts):
        return "private or unsuitable content"
    if any(s and len(s) > 600 for s in parts):
        return "keep each text field under 600 characters"
    if (
        not _key(item.title)
        or len(item.title) > 80
        or INVALID.search(item.title)
        or PREFIX.match(item.title)
        or len(item.project or "") > 80
        or len(item.links) > 5
    ):
        return "use a short topic and at most five existing links"
    if (
        len(item.fact) < 14
        or len(item.fact.split()) < 3
        or _TRANSIENT.search(item.fact)
        or item.fact.startswith(("#", "---"))
    ):
        return "no durable fact"
    if item.category == "milestone":
        if not (item.project and item.decision and item.next_step) or item.previous_fact:
            return "a milestone needs a project, decision and next step"
    elif any((item.decision, item.next_step, item.open_questions)):
        return "handoff fields require a milestone"
    if item.category == "project" and not item.project:
        return "a project needs a name"
    return None


def _body_fact(note: Note) -> str:
    body = re.sub(r"\A# [^\n]+\n+", "", note.content)
    return body.split("\n\n", 1)[0].removeprefix("**Outcome**").strip()


def _review(note: Note) -> CaptureResult:
    return CaptureResult(
        status="review",
        path=note.path,
        title=note.title,
        reason="read and reconcile the existing note before changing it",
    )


def capture(
    vault: SharedVault, item: Candidate, *, extra_tags: tuple[str, ...] = (),
    evidence: tuple[str, ...] = (),
) -> CaptureResult:
    """Check and commit in the same writer lock, including across assistant processes."""
    with vault.write_lock():
        if not enabled(vault):
            return CaptureResult(status="paused")
        reason = _reject(item)
        if reason:
            return CaptureResult(status="skipped", reason=reason)

        previous: Note | None = None
        entities: list[Note] = []
        project = _key(item.project or "")
        topic = _key(item.title)
        fact = _key(item.fact)
        terms = _terms(fact)
        notes: dict[str, Note] = {}
        for note, _ in vault._scan():
            notes[note.path] = note
            fields, _ = _split(note.markdown)
            same_project = project == _key(str(fields.get("project") or ""))
            same_topic = _key(PREFIX.sub("", note.title)) == topic
            if same_project:
                existing = _key(_body_fact(note))
                if existing == fact:
                    if item.outputs and item.outputs.markdown() not in note.content:
                        return _review(note)
                    return CaptureResult(status="duplicate", path=note.path, title=note.title)
                if not same_topic and len(terms) >= 3 and _terms(existing) == terms:
                    return _review(note)
            if (
                project
                and same_project
                and note.metadata.type == "entity"
                and "project" in note.metadata.tags
            ):
                entities.append(note)
            if same_topic:
                if not same_project or previous is not None:
                    return _review(note)
                previous = note

        if any(path not in notes for path in item.links):
            return CaptureResult(status="skipped", reason="unknown related note")
        if not previous and item.category == "project" and entities:
            return _review(entities[0])
        links = list(item.links)
        if len(entities) == 1 and entities[0] != previous:
            links.append(entities[0].path)

        kind: Kind = "core"
        tags = ["auto-memory", item.category, *extra_tags]
        content = item.fact
        if item.category == "project":
            kind = "entity"
            tags.append("active")
        elif item.category == "milestone":
            kind = "episodic"
            details = ""
            if item.outputs:
                tags.append("outputs")
                details = item.outputs.markdown() + "\n\n"
            content = (
                f"**Outcome**  {item.fact}\n\n{details}**Decisions**  {item.decision}\n\n"
                f"**Open questions**  {item.open_questions or 'None.'}\n\n"
                f"**Next step**  {item.next_step}"
            )

        if previous:
            # Only edit the exact previously read sentence of a managed note.
            # Preserve human additions, wikilinks, metadata and original authorship.
            old = _body_fact(previous)
            if (
                not item.previous_fact
                or old != item.previous_fact
                or previous.metadata.type != kind
                or kind == "episodic"
                or not set(tags).issubset(previous.metadata.tags)
                or previous.path in links
            ):
                return _review(previous)
            head, sep, rest = previous.content.partition("\n\n")
            if not head.startswith("# ") or not sep or not rest.startswith(old):
                return _review(previous)
            content = head + sep + item.fact + rest[len(old) :]
            tags = previous.metadata.tags
        elif item.previous_fact:
            return CaptureResult(status="review", reason="the previous note was not found")

        if evidence:
            if previous or not all(
                re.fullmatch(r"\[Source · line \d+\]\(#sources/[a-f0-9]{32}/[a-f0-9]{32}/\d+\)", ref)
                for ref in evidence
            ):
                raise MemoryFormatError("Invalid source reference.")
            content += "\n\n" + "\n".join(evidence)
        result = vault.save_memory(
            previous.title if previous else item.title,
            content,
            kind,
            previous.metadata.importance
            if previous
            else ("high" if item.category == "preference" else "medium"),
            tags,
            list(dict.fromkeys(links)),
            item.project,
            expected=previous.markdown if previous else "",
        )
        written = vault.read_memory(result.path)
        if written.metadata.id != result.metadata.id or item.fact not in written.content:
            raise MemoryFormatError("Could not verify the automatic memory.")
        return CaptureResult(
            status="updated" if previous else "created", path=written.path, title=written.title
        )
