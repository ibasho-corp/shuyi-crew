#!/bin/sh
# One of Shuyi Studio's rails (docs/studio-plugins.md, ticket 0115): it
# runs `shuyi-crew hook claude-code <event>`, its input and its answer as
# they are. Until shuyi-crew is installed (one press in the band), it does
# nothing and exits 0, so no hook fails on an edit, a commit or a turn.
# Git starts it (`git -c alias...`), as every Crew project has git and
# its shell, on Windows too.
command -v shuyi-crew >/dev/null 2>&1 || exit 0
exec shuyi-crew hook claude-code "$@"
