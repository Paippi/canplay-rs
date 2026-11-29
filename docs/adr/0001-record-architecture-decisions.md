# 0001. Record architecture decisions

- **Status:** Accepted
- **Date:** 2026-11-29

## Context

canplay makes many judgement calls (how to guess the original audio track, how to rank
subtitles, what belongs in the library). Without a record, the reasons behind them are
lost, and later changes risk undoing a choice that was made for a good reason.

## Decision

Architectural decisions are recorded as ADRs in `docs/adr/`, one Markdown file per
decision, following [`template.md`](template.md). A decision is recorded when it affects
the public API, the crate's scope or behaviour that users rely on, or when it was a
real choice between alternatives.

## Alternatives considered

- **Commit messages and issues only:** hard to find later, and scattered.
- **A single design document:** tends to be rewritten, losing the history of why things changed.

## Consequences

Each significant change comes with a short record. Records are append-only: a changed
decision gets a new ADR that supersedes the old one.
