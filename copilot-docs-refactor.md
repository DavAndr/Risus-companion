# Task: refactor the Risus Companion documentation

## Goal
Make the documentation accurate, complete and free of duplication. Each fact lives in **one** document; the others link to it.

This is a **documentation-only** task. Do not change code, tests, build scripts or configuration. If you find a bug, record it in `PENDIENTES.md` and tell me.

Write the project documents in Spanish, keeping their existing tone. Write your plan and reports to me in English.

## Inputs
- `docs/ARQUITECTURA-SRS.md`: the current SRS.
- `docs/ARQUITECTURA.md`, `docs/SUPUESTOS.md`, `docs/PENDIENTES.md`.
- `docs/investigation-report.md`: historical record. Do not edit it.
- `README.md` and any other Markdown in the repository.
- The source code and tests.

Any older, longer version of the SRS is **deprecated**. Do not restore it, copy from it or reuse its numbering, even if you find it in the repository or git history.

## Ground rules
1. The code is the source of truth for current behaviour. The documents are claims to check.
2. No current requirement, gap or decision disappears silently. Each one ends up kept, updated, moved, merged or retired, with a reason.
3. Keep the IDs of the current SRS. Give new items unused IDs and never reuse a retired one.
4. "Implemented" needs code evidence. "Verified" needs a run that you or a recorded report performed, with date, commit, platform and Android API level. Keep the two separate.
5. Never carry a test or device result over to a newer commit as if it were rerun.
6. If you are unsure, write "no verificado" and add a question. Do not guess.

## Target structure
| Document | Contains | Does not contain |
|---|---|---|
| `ARQUITECTURA.md` | Components, layers, main flows, data model, persistence, platform bridge | Status labels, test results, commit hashes, open gaps |
| `ARQUITECTURA-SRS.md` | Requirements (ID, statement, status, evidence), verification log, snapshot commit, traceability | Long explanations of how things work |
| `SUPUESTOS.md` | Game-rule interpretations and product decisions, each with an ID | Implementation or test status |
| `PENDIENTES.md` | Gaps and open questions with stable IDs | Items already resolved |

Every `GAP-` ID cited in the SRS must be defined in `PENDIENTES.md`.

## Phase 1: audit and plan, then STOP
1. Record the branch, commit and `git status`. If there are uncommitted code changes, ask me whether to commit them first.
2. Build an ID table from the current documents: ID → current text → what the code does (`file:line`) → action → new location.
3. Check every current claim against the code, including these suspected conflicts:
   - NFR-010 is marked implemented, while `PENDIENTES.md` says touch targets still need device confirmation. Check which controls actually use the token.
   - `PENDIENTES.md` says there is no handling for activity recreation; the SRS says pending export data is saved.
   - `PENDIENTES.md`, the report and the SRS refer to different base commits.
   - The advancement rule (creation dice derived from history) and the draft retry behaviour are decisions that `SUPUESTOS.md` does not record.
   - `SUPUESTOS.md` mixes platform behaviour (SAF, share) with game rules.
   - References such as "pasos 19–21" and "SAC" have no definition in these documents.
4. Document the limits of the advancement fix as they are in code: rename, removal, duplicate names and ambiguous history. Say which cases have tests.
5. Check `PENDIENTES.md` for known gaps: flush on Android pause/stop, TalkBack support, `allowBackup`, export/import round trip, share delivery and activity recreation. Verify each before listing it.
6. Check coverage against the code: list behaviour that exists but has no requirement (for example game tools, navigation and Back, data validation, persistence errors and settings). Propose new requirements for it.

Write `docs/doc-refactor-plan.md` with the ID table, the coverage gaps, conflicts found, proposed outline of each document and your questions. **Then stop and wait for my approval.**

## Phase 2: rewrite
Apply the approved plan. Commit one document at a time.

## Phase 3: verify
Run these checks and show me the output:
- Every ID in the pre-refactor documents appears in the final SRS, `PENDIENTES.md` or a "retired" table. List any that do not (expected: none).
- No ID is defined twice.
- Every cited file path exists.
- Every internal link resolves.
- `git diff --stat` shows documentation files only.

Finish with a short summary: what moved, what was retired and why, what remains unverified, and any bugs you noticed. Then delete `docs/doc-refactor-plan.md` if I agree.
