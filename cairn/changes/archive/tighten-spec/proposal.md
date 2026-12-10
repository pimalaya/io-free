---
cairn: change
id: tighten-spec
status: landed
created: 2026-12-10
---

# Tighten the spec to the Cairn v0.2.0 size recommendations

## Why

Cairn v0.2.0 has agents read the whole spec before working, and recommends a capability file under 10,000 characters and a paragraph under 600. On 2026-12-10 the spec held 56,359 characters: requests.md 22,483, vocabulary.md 15,662, buffers.md 11,605, driver.md 6,609, with 16 paragraphs over 600.

## What

A wording pass, no behaviour change: no requirement added, removed or changed in meaning, so no delta.

- Keep every requirement and scenario name, every identifier and number, every SHALL, SHOULD and MAY.
- Cut rationale ("so that ..." justifying a rule), notes on other crates' behaviour, and repetition between a requirement and its scenarios.
- Split paragraphs over 600 characters.
- Leave untouched the 8 requirements that in-flight deltas MODIFY (push-protocols, the-app-catalogue): they will be replaced when those land.
- Do not split capabilities. requests.md stays over 10,000 characters: its requirements are all normative.
