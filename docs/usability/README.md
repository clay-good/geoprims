# Release usability check

The launch plan requires a 5-second glance test and a task test, and the field UX task calls for 5 testers per domain. Record real observations here; a code test or an AI walkthrough does not count as a participant.

For each hero tool tested, give the participant a realistic question and start on that tool's page on a phone. After 5 seconds, ask what answer they saw and whether it was an example or their own result. Then ask them to enter the supplied values, find the answer and its source, and report a suspected error. Repeat at 320 px, phone landscape, 200% zoom, and WebKit. Record failures before changing the page, then retest the revised page.

Use one file per session: `YYYY-MM-DD-audience-participant-N.md`. Keep names and contact details out of this repository.

| Field | Record |
|---|---|
| Audience and tool | Pilot, drone operator, surveyor, or developer; tool id |
| Device and browser | Screen size, orientation, browser, zoom |
| Given task and values | The exact prompt and inputs |
| 5-second result | Correct answer and example status identified: yes/no |
| Task result | Correct answer reached without help: yes/no; time and missteps |
| Source and report | Source found: yes/no; report path found: yes/no |
| Defects | Issue links and retest result |

Compute the pass rate for each tested hero tool from these records. The current [launch bar](../../openspec/changes/plan-launch-and-value-proof/design.md) is at least 80% for the glance and task tests. Practitioner correctness reviews are recorded separately in [review-signoffs.md](../review-signoffs.md).
