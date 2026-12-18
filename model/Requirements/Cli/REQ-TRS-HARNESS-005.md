---
type: Requirement
id: REQ-TRS-HARNESS-005
name: "check-staged --commit-msg refuses an agent's commit of a protected path, by the W760 audit's rule, and never a person's"
status: draft
reqDomain: software
reqClass: system
breakdownAdr: Decisions::HarnessADR
tags:
  - cli
  - agents
---

`syscribe check-staged --commit-msg <file>` is the commit-time backstop of `ADR-SYS-HARNESS-001` decision 2: the
check git runs as a `commit-msg` hook, which sees both the message and the author.

1. {#refuse} It shall refuse the commit (exit `1`) when both hold:
   - the commit is an agent's by the rule the `W760` history audit applies, implemented once and shared: the message
     in `<file>` carries a `Syscribe-Actor` trailer, or the author name (`git var GIT_AUTHOR_IDENT`, which honours
     `GIT_AUTHOR_NAME`) matches `[agents] actors`, and the message does not carry `Syscribe-As: human`;
   - a staged path anywhere in the repository (added, modified or deleted) is protected: it matches
     `[agents] protected_paths` spelled relative to the repository or to the model root, as `guard` and the
     guarded-write engine match it (`Policy::check_path`), less the evidence-sidecar exemption the audit applies
     (`sidecar_writers`, `sidecar_audit`).
2. {#message} The refusal shall name each protected path with its rule and glob, who the agent is, and how a person
   commits the change.
3. {#people} A commit that is not an agent's shall never be refused, nor any commit when there is no `[agents]` table
   or no `protected_paths`. Comment lines and anything below git's scissors line are not part of the message.
4. {#install} `check-staged --install-hook` shall install a `commit-msg` hook running this check next to the
   `pre-commit` hook, honouring `core.hooksPath`; a hook it did not write is never overwritten (it prints the line to
   add and exits `1`), and the hook lets the commit through with a message when `syscribe` is not on `PATH`, as the
   pre-commit hook does.
5. {#note} A plain `check-staged` run (the pre-commit hook) shall name the staged protected paths, without refusing on
   them, since the message is not known yet; `--json` carries them as `protectedPaths`.

(GH #485, owner decision of 2026-12-18.)
