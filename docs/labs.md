# Lab files (`.wblab`)

A lab is a guided exercise: a starting network, instructions, an optional PDF
worksheet, goals the engine checks live, and written questions. Open one from
**Labs** in the header. Built-in labs live in `public/labs/` and are listed in
`BUILTIN_LABS` in `src/lib/lab.svelte.ts`.

A `.wblab` file is plain JSON:

```jsonc
{
  "format": "wirebench-lab",
  "version": 1,
  "id": "branch-office-troubleshoot",
  "title": "Troubleshoot a branch office",
  "summary": "One line shown under the title.",
  "level": "Beginner",          // optional
  "minutes": 25,                // optional
  "instructions": "## Scenario\n...",   // Markdown: headings, lists, tables, **bold**, `code`
  "pdf": "labs/worksheet.pdf",  // optional: a path bundled with the app, or a data:application/pdf;base64,... URL
  "goals": [ ... ],
  "questions": [ { "id": "faults", "text": "List each fault you found." } ],
  "network": { "devices": [...], "links": [...], "seq": {} }   // same shape as Export
}
```

A lab you share as a single file should embed its PDF as a `data:` URL. The
learner can also open any PDF from the Worksheet tab.

## Goals

Goals name devices by their display name (case-insensitive). They are checked
by the Rust engine (`crates/netsim/src/lab.rs`) every time the network changes.

| type | fields | met when |
|---|---|---|
| `ping` | `from`, `to`, `expect` (default `true`) | a full ping (request and reply) from `from` to IP `to` succeeds (or fails, if `expect` is `false`) |
| `cable` | `a`, `b` | the two devices are cabled directly |
| `address` | `device`, `port` (default `eth0`), `ip`, `prefix` (optional) | the interface has that address |
| `gateway` | `device`, `ip` | the PC's default gateway is that address |
| `dhcp` | `device`, `subnet` (optional, e.g. `192.168.20.0/24`) | the host uses DHCP and holds the address a DHCP server would give it now (inside `subnet`, when given) |
| `resolve` | `from`, `name`, `ip` (optional) | `from` can look up `name` through its DNS server (and gets `ip`, when given) |

Every goal also has an `id` and the `text` the learner sees.

Tip: prefer `ping` goals. They test the outcome, so any correct fix passes and
the goal list does not give the answer away.

## Making a lab

1. Build the starting (broken) network in Wirebench and **Export** it.
2. Put the exported JSON under `"network"` and add the fields above.
3. Add a test to `crates/netsim/src/lab_tests.rs` that checks the lab starts
   unsolved and that your intended fixes solve it, like the branch office test.
