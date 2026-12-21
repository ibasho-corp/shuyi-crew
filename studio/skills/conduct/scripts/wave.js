export const meta = {
  name: 'shuyi-crew-wave',
  description: 'Launch one worker per launch row of a shuyi-crew step answer and return what each said last',
  whenToUse: 'A conductor of Shuyi Crew that waits on one wave: pass the step answer (shuyi-crew/step/v1) as args',
  phases: [
    { title: 'Workers', detail: 'one worker per launch row, its prompt sent as it is' },
  ],
}

// An example of one wave as a Claude Code workflow script (the conduct
// skill, step 3; crates/shuyi-crew/schemas/step.v1.json). Run
// `shuyi-crew step --harness claude-code` first and pass its answer as
// `args`: the step has already made each item's worktree and branch and
// journaled its start, so this script starts nothing in the journal and
// makes no worktree of its own.
//
// It decides nothing. It launches the `launches` rows and no other: a
// `resume`, `unlaunched` or `ask` row is the conductor's to read (the
// skill's journal-event table), so it is named in the log and left.
// Each worker lands its own item and journals its own finish; what this
// returns is only what each one said last. The journal is the record:
// read it with `shuyi-crew step --harness claude-code` once this returns.
//
// Its limits. A script is given no id of the agents it starts, so no
// handle is recorded with `shuyi-crew journal sessions`: the studio pane
// can't open these workers, and the hooks that know a worker by its
// handle (the sub-agent ceiling, the permission request denied while
// hands-off) don't know them. Use it for a wave you wait on with the
// user there; launch through the Agent tool, whose ids are the handles,
// for anything else. It never changes a permission mode, and passes no
// flag that allows every call.

const answer = args || {}
if (answer.schema !== 'shuyi-crew/step/v1') {
  throw new Error('pass the answer of `shuyi-crew step --harness claude-code` as args')
}
if (answer.error) {
  throw new Error(`the step failed, so nothing is launched: ${answer.error}`)
}

const left = [
  ['resume', answer.resume],
  ['unlaunched', answer.unlaunched],
  ['ask', answer.ask],
  ['not_started', answer.not_started],
]
for (const [list, rows] of left) {
  for (const row of rows || []) {
    log(`${row.item} is under \`${list}\`: not launched here, yours to read`)
  }
}

const rows = answer.launches || []
if (rows.length === 0) {
  log('the step started nothing: no worker to launch')
}

phase('Workers')
const ended = await parallel(
  rows.map((row) => () =>
    agent(row.prompt, {
      label: `${row.item} on ${row.branch}`,
      phase: 'Workers',
      model: row.model,
      effort: row.effort,
    }).then((said) => ({ item: row.item, start: row.start, said })),
  ),
)

return {
  workers: rows.map((row, i) => ({
    item: row.item,
    start: row.start,
    worktree: row.worktree,
    // null: the worker was skipped, or died with nothing said. Its start
    // is still open: the next step says what to do with it.
    said: ended[i] ? ended[i].said : null,
  })),
  next: 'shuyi-crew step --harness claude-code',
}
