# Working in this repo

- **SPEC.md is locked.** Implement what it says. If the design is wrong,
  stop and propose an amendment in Handoff.md — never silently diverge.
- **PLAN.md is the work order.** Work the current phase; later phases gate
  on its report.
- **Claim before you touch.** Add a row to the Handoff.md claim log (date,
  seat, step, branch) before starting a step; one branch per task,
  `agent/<role>/<ticket>`.
- **Definition of Done** for any step: the phase's verification evidence
  (logs, measurements, hashes) recorded in Handoff.md. A claim of a
  hardware pass without collected evidence is not done.
- **Names:** never the owner's personal name in commits, issues, or PR
  text — write "Decision" or "the owner".
- Comments explain WHY, in plain sentences — never restate the code.
