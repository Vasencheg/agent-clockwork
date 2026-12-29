#!/bin/sh
# Puts three tasks on the board, as the architect would. No agent starts here.
set -e

# Creates a task and prints its ID. If cwk refuses, the script ends there.
new() {
    answer=$(cwk task new "$@" --branch feat/strike) || exit 1
    echo "$answer" | awk '$1 == "✓" { print $2 }'
}

build=$(new "Teach the clock to strike" --role developer --gives code:file --brief - <<'END'
`python3 clock.py` strikes as well as tells the time: below the sentence it prints one
line with a `Bong!` for each stroke.

- On the hour it strikes the hours of a twelve-hour clock: 9 strokes at 9:00, and 3 at 15:00.
- At half past it strikes once.
- At any other minute it does not strike, and prints no second line.

Before you write anything, ask the person whether the clock should be silent at night, and
from when until when.
END
)

review=$(new "Check the strokes" --role reviewer --kind review \
    --needs "$build.code" --gives result:verdict --brief - <<'END'
Run the tests, then the clock itself at midnight, at noon, at 9:00, 15:00, 15:30 and 15:45.
Compare it with the brief and with what the person answered about the night.
END
)

merge=$(new "Merge the strike" --role integrator --needs "$review.result" --brief - <<'END'
Bring feat/strike into the main branch.
END
)

echo "Three tasks are on the board: $build builds, $review checks, $merge merges."
