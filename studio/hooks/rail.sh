#!/bin/sh
# One of Shuyi Studio's rails (docs/studio-plugins.md, ticket 0115): it
# runs `shuyi-crew hook claude-code <event>`, its input and its answer as
# they are. Until shuyi-crew is installed (one press in the band), it does
# nothing and exits 0, so no hook fails on an edit, a commit or a turn.
# It exits 0 whatever shuyi-crew's exit code (ticket 0138): a refusal is
# JSON on standard output, and Claude Code reads a hook's exit 2 as "block
# this tool call", which a broken shuyi-crew must never say.
# Git starts it (`git -c alias...`), as every Crew project has git and
# its shell, on Windows too.
command -v shuyi-crew >/dev/null 2>&1 || exit 0
shuyi-crew hook claude-code "$@"
code=$?
if [ "$code" -ne 0 ]; then
  echo "shuyi-crew hook claude-code $* exited $code: that blocks nothing" >&2
fi
exit 0
