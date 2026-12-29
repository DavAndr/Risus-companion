# Task: investigate, then fix, three suspected problems in Risus Companion

## Your role
You are working on a Rust + Slint app (desktop and Android) that you should treat as a black box until you have read the code. `ARQUITECTURA-SRS.md` describes it, but **the document is a set of claims, not proof**. Where code and document disagree, the code wins, and you report the difference.

The three problems below came from reviewing that document only. None has been confirmed in code. Any of them may be wrong, partly right, or worse than described.

## Ground rules
1. **No production code changes until Phase 1 is finished and I have approved your report.** Tests that reproduce a problem and temporary logging are allowed.
2. Mark every finding as **OBSERVED** (you ran it), **READ** (seen in code, cite `file:line`) or **INFERRED** (your reasoning). Never present one as another.
3. Never say something works unless you ran it. If you cannot run it (for example, no Android device), say so and give me the exact manual steps.
4. Do not discard, stash or overwrite uncommitted work. Check `git status` first.
5. One problem per commit. No unrelated refactors, renames or dependency upgrades (including Slint).
6. Domain rules belong in `risus-core`, persistence in `risus-store`, UI wiring in the app crate.
7. User-visible text is Rioplatense Spanish, following the existing translation and message files.
8. If a decision changes game rules, data format or user-visible behaviour, ask me.

## Phase 0: orientation
1. Read `ARQUITECTURA-SRS.md`, the workspace `Cargo.toml`, and the build script in `scripts/`.
2. Record the branch, commit hash and `git status`.
3. Run and record the baseline:
   ```
   cargo test --workspace
   cargo clippy --workspace --all-targets
   cargo fmt --all --check
   ```
4. Note existing failures. Do not fix them unless they block this task.
5. State whether you can build the APK and whether a device or emulator is available.

## Phase 1: investigate (no fixes)

### A. Advanced characters may become impossible to save
**Suspicion:** advancement raises cliché dice, but validation still applies creation limits (`max_cliche_dice`, budget), so the editor rejects the character later.

Find out:
- How `validate_character()` works, and the severity of each code.
- Every caller: editor save, advancement persistence, import, draft recovery.
- Whether anything already exempts advancement (check `advancement_history` usage).
- What happens with GM mode on and off.

Reproduce with tests. Start with a fully spent, valid character (budget 10, clichés 4/3/3, no hooks or tale), advance it, validate again, then try a name-only edit through the editor's save path. Cover:
- A cliché going from 4 to 5.
- A `new_cliche` advance.
- A double-pump cliché advance.
- Several advances in a row.
- Renaming or removing an advanced cliché (history stores `cliche_name`).
- A duplicated character, and an export/import round trip.
- A brand-new character above the limit, which **must still be rejected**.

Then propose at least two designs with trade-offs, for example: deriving advancement dice from history, or storing creation-time state separately from current dice. Say how each treats existing saved files and whether it needs a schema migration. **Do not choose the rule yourself.**

### B. Android export may not write the file
**Suspicion:** Rust discards the export bytes and passes a suggested filename where Java expects a source path.

Find out:
- Trace the whole path: `transfer.rs` → `FilePicker` → Android picker → `android_bridge.rs` JNI call → `RisusActivity.requestExport` → activity result → event back to Rust → UI state.
- Check that the JNI signature matches the Java method.
- Check whether something else creates the source file, which would make the suspicion wrong.
- Follow both **export** and **share**.
- What happens to `io_pending` and the status message on success, cancel and failure.
- What happens if the activity is recreated while the picker is open.

Reproduce on a device if possible: capture `adb logcat`, and check whether the chosen destination ends up missing, empty or complete. Otherwise, give me those steps and label your conclusion READ or INFERRED.

Propose a fix. Compare passing bytes to Java against writing a temporary file in the app cache, especially for activity recreation and cleanup.

### C. Draft autosave errors may be silent
**Suspicion:** the debounce timer callback ignores save errors, although ERR-007 says draft errors are shown (ERR-008 and GAP-009 say otherwise).

Find out:
- What `draft_saver.rs` does with errors from the timer and from `flush()`.
- Every place `flush()` and `cancel()` are called, and what each does with the result.
- Whether a failed pending draft is kept for retry or lost.
- How the timer callback could update `error_message` without a `RefCell` double borrow.

Reproduce with a fake repository whose draft save fails.

Also check whether `flush()` runs when Android pauses or stops the app. **Report this only; do not fix it in this task.**

### Deliverable, then STOP
Write `docs/investigation-report.md`. For each of A, B and C include:
- **Verdict:** confirmed, not reproduced, or different from described.
- **Evidence:** commands, output, `file:line`, labelled OBSERVED, READ or INFERRED.
- **Root cause.**
- **Proposed fix:** files to change, tests to add, risks.
- **Questions for me.**

Then **stop and wait for approval**.

## Phase 2: fix (only what I approve)
Order: A, then B, then C, unless your findings justify another.

For each one:
1. Write a test that fails for the confirmed cause, and show it failing.
2. Make the smallest fix that addresses the root cause.
3. Show the test passing, then rerun all Phase 0 commands.
4. Commit separately.

If reality stops matching your report, stop and tell me instead of improvising.

Minimum acceptance criteria:
- **A:** a legally advanced character can be saved and reopened with GM mode off; creation limits still apply to new characters; old JSON files still load.
- **B:** the exported file is complete and can be imported back; share works; cancel and failure clear `io_pending`; success is reported only after the write succeeds; desktop export still works.
- **C:** a failed autosave shows one clear message without repeating endlessly; the draft is not silently dropped; a later successful save recovers cleanly.

## Phase 3: update the document
After the fixes, update `ARQUITECTURA-SRS.md` in Spanish to match the code:
- Correct the affected requirements, status labels and gaps (including ERR-007/008 and GAP-009).
- Add the missing traceability rows: REQ-001–013, REQ-050–065, NFR, ERR and BUILD, using real file paths.
- Give NFR-010 the actual touch size values from `theme.slint`.
- Add the commit hash the snapshot describes.

Anything not verified on a device stays marked as partial.

## Final report
List what changed, what you ran and its results, what I still need to test by hand, and anything you noticed but deliberately left alone.
