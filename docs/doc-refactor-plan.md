# Documentation Refactor Plan - Phase 1

## Snapshot and worktree

- Branch: `refactor/estructura`
- Commit before the code-only commit: `f2cde777f9d032d61c51c1f47b391aabc7b1cf0a`
- Commit after committing the requested code changes: `bfe6b86a4a53256562ca631afd840c5b68375b21`
- `git status` after the code-only commit:
  - deleted: `copilot-fix-first.md`
  - modified: `docs/ARQUITECTURA-SRS.md`
  - modified: `docs/ARQUITECTURA.md`
  - untracked: `copilot-docs-refactor.md`
- The code changes in `app/src/tests.rs` and `app/src/transfer.rs` were committed first as requested.
- The current documentation snapshot is the uncommitted documentation currently in the worktree. Its code snapshot should be `bfe6b86` after Phase 2 approves the rewrite.
- No code, tests, build scripts, or configuration were changed during this audit.

## ID table

The table below covers every ID currently present in `docs/ARQUITECTURA-SRS.md`.
“Code behavior” is based on the current source at commit `bfe6b86`.

| ID | Current text | Code behavior (`file:line`) | Action | New location |
|---|---|---|---|---|
| REQ-001 | Create local characters with initial budget | `callbacks.rs:87-98` creates with settings budget; `character.rs:120-132` initializes it | Keep; clarify initial budget and local storage | SRS |
| REQ-002 | List/search by name or cliche | `character_library.rs:57-69` searches name and cliche | Keep | SRS |
| REQ-003 | Edit name, budget, Tale, Hooks, Lucky Shots and cliches | `editor.rs:181-397` updates all fields; UI is in `app/ui/main.slint` | Keep; fix evidence path to `main.slint` | SRS |
| REQ-004 | Validate name, cliches, dice, Hooks, Lucky Shots and budget | `validation.rs:66-126` validates structural and creation rules | Keep; mention warnings and GM severity | SRS |
| REQ-005 | Advanced character can be edited without lowering new-character limits | `character.rs:177-200` derives creation budget; `validation.rs:66-126` applies limits | Keep; add ambiguity limits to SUPUESTOS | SRS |
| REQ-006 | Register four advancement modes | `advancement.rs:45-86` records; `app/src/advancement.rs:81-195` drives modes | Keep | SRS |
| REQ-007 | Preserve and show advancement history | `character.rs:93-95`; `app/src/advancement.rs:200-256` | Keep | SRS |
| REQ-008 | Duplicate with new UUID | `character.rs:145-150`; `character_library.rs:45-48` | Keep | SRS |
| REQ-009 | Delete with confirmation | `editor.rs:75-100`; `callbacks.rs:139-156` | Keep; fix evidence path to `main.slint` | SRS |
| REQ-010 | Recover global draft | `state.rs:46-98`; `risus-store/src/lib.rs` loads draft | Keep | SRS |
| REQ-011 | Import/export JSON with 5 MiB limit | `transfer.rs:26-48`, `transfer.rs:50-110`; store import/export | Keep; separate desktop/Android verification | SRS |
| REQ-012 | Configure budget, cliche cap, Hooks, GM and theme | `settings.rs:13-63` | Keep; include input validation/save failure | SRS |
| REQ-013 | Local storage without server/account | `risus-store/src/lib.rs`; `state.rs:46-100` | Keep | SRS |
| REQ-050 | Import JSON from desktop | `platform/desktop.rs:7-26`; `transfer.rs:4-48` | Keep | SRS |
| REQ-051 | Export JSON from desktop | `platform/desktop.rs:27-46`; `transfer.rs:50-110` | Keep | SRS |
| REQ-052 | Share from desktop | `platform/desktop.rs:47-55` delegates to save-export | Keep; clarify it opens a save destination | SRS |
| REQ-053 | Import JSON through Android SAF | `platform/android.rs:7-14`; `RisusActivity.java:31-39`, `81-109` | Keep | SRS |
| REQ-054 | Export complete bytes through Android SAF | `platform/android.rs:16-33`; `android_bridge.rs:48-69`; Java `58-69`, `115-132` | Keep; split implementation and verification | SRS |
| REQ-055 | Share exported JSON on Android | `platform/android.rs:35-52`; Java `139-147` opens chooser | Keep; current delivery is unverified | SRS |
| REQ-056 | Cancel file operation without visible error | `transfer.rs:14-24`, `transfer.rs:78-94`; Java `89-94`, `118-122` | Keep | SRS |
| REQ-057 | Show file import/export errors | `transfer.rs:19-23`, `transfer.rs:89-93`; `presentation.rs:85-88` | Keep | SRS |
| REQ-058 | Prevent simultaneous file operations | `state.rs:40`; `transfer.rs:5-10`, `55-74` | Keep | SRS |
| REQ-059 | Clear `io_pending` on success/cancel/failure | `transfer.rs:14-24`, `78-94`; `lib.rs:92-120` | Keep; current code fix is in `bfe6b86` | SRS |
| REQ-060 | Report success only after write completion | Java `115-132`; `android_bridge.rs:178-195`; `lib.rs:92-120` | Keep; verification not carried | SRS |
| REQ-061 | Preserve pending export across activity recreation | Java `42-55`, `58-69`, `115-132` | Keep; implementation present, recreation unverified | SRS |
| REQ-062 | Retry failed draft | `draft_saver.rs:51-59`; test `tests.rs:245-262` | Keep; document retry decision | SRS |
| REQ-063 | Show clear draft-save error | `draft_saver.rs:39-48`; `editor.rs:102-140` | Keep | SRS |
| REQ-064 | Clear draft error after later success | `editor.rs:102-140`; test `tests.rs:293-326` | Keep | SRS |
| REQ-065 | Preserve draft after failed `flush()` | `draft_saver.rs:51-59`; test `tests.rs:245-262` | Keep | SRS |
| ERR-007 | Resolved: draft timer reports errors | `draft_saver.rs:39-48`; `editor.rs:102-140` | Retire from active requirements; keep in retired table | SRS retired table |
| ERR-008 | Resolved: error reported once and cleared by success | `draft_saver.rs:39-48`; test `tests.rs:293-326` | Retire from active requirements; keep in retired table | SRS retired table |
| ERR-009 | Resolved: failed flush preserves pending | `draft_saver.rs:51-59`; test `tests.rs:245-262` | Retire from active requirements; keep in retired table | SRS retired table |
| GAP-009 | Android lifecycle gap | Java has no `onPause`/`onStop` or explicit flush | Move to PENDIENTES and define it there | PENDIENTES |
| NFR-001 | Safe Rust and no unsafe in core | `risus-core/src/lib.rs` | Keep; avoid claiming a broader unsafe audit | SRS |
| NFR-002 | Atomic persistence with temp, sync_all and rename | `risus-store/src/lib.rs:496-528` | Keep | SRS |
| NFR-003 | JSON v1/v2 compatibility | `risus-store/src/lib.rs`; `risus-store/tests/compat.rs` | Keep | SRS |
| NFR-004 | 5 MiB import limit | `transfer.rs:26-48`; Java `81-109` | Keep | SRS |
| NFR-005 | Local operation without server | `risus-store/src/lib.rs`; `state.rs` | Keep | SRS |
| NFR-006 | Rioplatense Spanish visible texts | `messages.rs`; `translations/es-AR.slint` | Keep; note hardcoded Rust strings remain | SRS |
| NFR-007 | Desktop/Android build from workspace | `Cargo.toml`, `app/Cargo.toml`, `Build-Android.ps1` | Keep | SRS |
| NFR-008 | Domain/store/app tests | `app/src/tests.rs`, core tests, store tests | Keep; test count is a verification entry, not a requirement | SRS |
| NFR-009 | Android API 24 minimum, target 37 | `app/Cargo.toml`; generated manifest target | Keep | SRS |
| NFR-010 | Accessible tactile targets, 48px token | `theme.slint:21`; `main.slint` and `cliche_editor.slint` use token, but many buttons hardcode 52px | Keep ID; rewrite to clarify all interactive controls and device verification | SRS |
| NFR-011 | JNI and Java signatures match | `android_bridge.rs:48-69`; Java `58-69` | Keep | SRS |
| NFR-012 | Preserve export data across activity recreation | Java `42-55`, `58-69` | Merge with REQ-061; retire NFR-012 | SRS retired table |
| BUILD-001 | `cargo test --workspace` | Verification command; current commit not rerun in this audit | Keep as verification log entry; mark current commit no verificado until rerun | SRS verification log |
| BUILD-002 | `cargo clippy --workspace --all-targets` | Verification command; current commit not rerun | Keep; mark current commit no verificado | SRS verification log |
| BUILD-003 | `cargo fmt --all --check` | Verification command; current commit not rerun | Keep; mark current commit no verificado | SRS verification log |
| BUILD-004 | Android x86_64 `cargo check` | Verification command; current commit not rerun | Keep; mark current commit no verificado | SRS verification log |
| BUILD-005 | Universal release build | Recorded result is older and not reusable | Keep; mark no verificado for current commit | SRS verification log |
| BUILD-006 | Complete SAF export in emulator | Historical report; no current-commit rerun | Keep; mark no verificado for current commit | SRS verification log |
| BUILD-007 | Android share chooser | Historical report; no current-commit delivery verification | Keep; mark no verificado for current commit | SRS verification log |
| BUILD-008 | Flush on Android pause/stop | No `onPause`/`onStop` and no explicit flush | Keep; link to GAP-009 and no verificado | SRS verification log |
| BUILD-009 | Android export/import round trip | Store round trip exists in memory; Android SAF round trip is not recorded | Keep; mark no verificado for current commit | SRS verification log |

## Conflicts and required actions

1. **NFR-010 is marked implemented, but the PENDIENTES item says touch targets need device confirmation.**
   - Code evidence: `theme.slint:21` defines `touch-target: 48px`.
   - `main.slint` and `cliche_editor.slint` use it on many controls, but many buttons hardcode `52px`.
   - No TalkBack/accessibility properties or device measurement were found.
   - Action: keep the ID, clarify that 48px is a code token, and separate “implemented” from “verified”. Add a device-confirmation question/gap.

2. **PENDIENTES says there is no activity-recreation handling, while the SRS says pending export data is saved.**
   - Java `onSaveInstanceState()` stores pending export bytes and share mode.
   - It does not persist navigation or the `io_pending` UI state.
   - No recreation test was found.
   - Action: preserve REQ-061, describe implementation accurately, and make GAP-009 explicitly “recreation behavior unverified” rather than “no handling”.

3. **PENDIENTES, the report and the SRS refer to different base commits.**
   - PENDIENTES says `4e6e020`.
   - `investigation-report.md` says `3afefb5`.
   - Current SRS says `f2cde77` with pending code changes.
   - Current code commit is `bfe6b86`.
   - Action: do not edit the historical report. Remove base-commit claims from architecture/PENDIENTES. Put only `bfe6b86` in the current SRS snapshot and record older commits only in the historical report.

4. **The advancement derivation rule and draft retry behavior are decisions not recorded in SUPUESTOS.**
   - Advancement: `creation_cliche_state()` derives original dice from history and preserves current dice when history is ambiguous.
   - Draft: failed `flush()` retains pending and allows retry; `cancel()` discards pending.
   - Action: add stable SUPUESTOS IDs for both decisions and explain the current fallback.

5. **SUPUESTOS mixes platform behavior with game rules.**
   - The final bullet describes SAF, share and 5 MiB.
   - Action: move platform behavior to ARQUITECTURA/SRS; keep only game-rule interpretations and product decisions in SUPUESTOS.

6. **“pasos 19–21” and “SAC” have no definition.**
   - “pasos 19–21” appears only in PENDIENTES and has no referenced plan.
   - “SAC” appears only as a question and is undefined.
   - Action: replace “pasos 19–21” with explicit GAP IDs. Remove “SAC” unless the user supplies a definition; otherwise retire the question with a reason.

## Advancement fix limits and test coverage

Current code uses history to derive creation dice. Its limits are:

- **Rename:** if the current name does not exactly match history, the code looks for a unique unmatched history group whose last `new_dice` equals the current dice. A rename is covered by `validation.rs:345-351`.
- **Removal:** a removed cliche is absent from current names, and a unique unmatched group can be considered. The test at `validation.rs:353-360` verifies the removed cliche does not keep the current cliche above the creation limit; it does not test reconstruction of the removed cliche itself.
- **Duplicate names:** advancement targeting is index-based and `advancement.rs:231-251` tests that advancing the second duplicate name changes only that index. The creation-rule derivation with duplicate current names is not tested.
- **Ambiguous history:** `character.rs:255-260` falls back to the current dice when matching is not unique. This fallback has no direct test.
- **Repeated advances, new-cliche and double-pump:** covered by `validation.rs:330-343`, `316-328` and `282-313`.
- **Duplicate character and JSON round trip:** covered by `validation.rs:362-374`.

The plan should state that rename/removal and repeated/new-cliche/double-pump cases have tests, while duplicate-name derivation and ambiguous-history fallback do not.

## PENDIENTES verification

| Gap/question | Code check | Proposed status |
|---|---|---|
| Flush on Android pause/stop | No `onPause`/`onStop` or explicit flush in Java; `DraftSaver` timer is the only save route | Keep as GAP-009, no verificado |
| TalkBack support | No Slint accessibility properties found; no device/TalkBack run recorded | Keep as GAP-003 or a dedicated accessibility gap, no verificado |
| `allowBackup` | No source manifest exists; generated `target/*/apk/AndroidManifest.xml` lacks explicit `allowBackup` | Add a gap/question for the backup policy; no behavior decision |
| Export/import round trip | Store round-trip test exists; Android SAF round trip is not recorded | Keep as verification gap, no verificado |
| Share delivery | Java opens Android chooser; no destination-app delivery result recorded | Keep as share gap, no verificado |
| Activity recreation | Java stores pending bytes/share mode; no recreation run recorded; navigation/`io_pending` are not persisted | Keep as lifecycle gap, clarify implementation vs verification |

## Coverage gaps and proposed requirements

Current behavior exists but has no direct requirement:

- **Game tools:** temporary scene dice adjustment and d6 roll. Proposed `REQ-014`.
- **Navigation and Back:** screen table, dirty-editor confirmation, tools/advancement return to sheet, list exits. Proposed `REQ-015`.
- **Startup partial load:** corrupt list/draft/settings produce warnings while available state still loads. Proposed `REQ-016`.
- **CRUD persistence failures:** `CharacterLibrary.save/delete` only updates cache after storage success. Proposed `REQ-017`.
- **Settings validation and persistence failure:** update existing `REQ-012` rather than add a duplicate.
- **Validation warnings and GM:** update existing `REQ-004` to describe warnings and GM severity.
- **Draft timer failure/recovery:** existing REQ-062/063/064/065 cover the behavior, but the SRS should separate timer save from explicit flush.

The SRS should keep existing IDs and add only unused IDs. Proposed new IDs are `REQ-014` through `REQ-017`; no existing ID is reused.

## Proposed document outline

### ARQUITECTURA.md

- System and workspace
- Components/layers
- Main flows
- Data model
- Persistence
- Platform bridge
- No status labels, test results, commit hashes or open gaps

### ARQUITECTURA-SRS.md

- Current snapshot commit and branch
- Requirements tables with ID, statement, status and evidence
- Verification log with date, commit, platform and Android API
- Traceability
- Retired IDs table
- No long architecture explanations

### SUPUESTOS.md

- Stable `SUP-` IDs
- Game-rule interpretations and product decisions only
- Advancement derivation decision
- Draft retry decision
- Platform behavior moved out

### PENDIENTES.md

- Stable `GAP-` IDs and `Q-` IDs
- Open gaps/questions only
- Every `GAP-` cited by the SRS defined here
- Resolved items removed

### doc-refactor-plan.md

- Delete after approval and Phase 3, if agreed.

## Questions for approval

1. Approve `bfe6b86` as the current code snapshot for the rewritten documents?
2. Should NFR-010 remain an NFR, or become a specific requirement for all interactive controls to have at least 48dp and a device verification?
3. What is the required Android lifecycle behavior for pause, stop, recreation and process death?
4. Should `allowBackup` be explicitly disabled, enabled, or left to platform default?
5. Should the advancement fallback for ambiguous history remain “preserve current state”, or should ambiguous data be rejected/questioned?
6. Should failed draft timer saves retain pending and be retried by a later flush, as the code currently does?
7. Should duplicate cliche names be considered an ambiguous history case, or should the derivation use index identity?
8. Is “SAC” an actual project term that needs a definition, or should the question be retired?
9. What is the exact definition of “pasos 19–21” in PENDIENTES?
10. Should the licensing question remain open, and what source should answer it?
11. Approve the proposed new requirement IDs `REQ-014` through `REQ-017`?
