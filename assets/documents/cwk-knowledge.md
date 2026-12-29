# Notes of a Role

What earlier sessions found out. Read them before you investigate anything technical, and
write one when you find something the next session would have to find again.

---

## Reading

Read with `cwk-knowledge-load`. Your prompt names the topics and not their texts. Read the ones that name the component,
the bus or the revision you are about to touch.

## Writing

Write down:

1. hardware quirks and errata: undocumented behaviour, pinmux conflicts, clock limits;
2. peculiarities of a BSP or an SDK: driver order, missing Kconfig symbols;
3. fixes and workarounds that you verified.

Do not write guesses, temporary hacks or network errors.

Look at the list first. If there is a note on the same component, extend it. Give the
**symptom** with the exact error, the **cause** with the version or revision, and the
**fix** with the exact value or change. Write with `cwk-knowledge-save`.

The topic has letters, digits, hyphens and underscores. Writing to a topic that exists
replaces its whole text. Read it back afterwards.

## Correcting

If a note contradicts the hardware in front of you, the hardware is right. Correct the
note. It says only what is true now; the journal keeps who changed it and when.

## Where the notes are

`<board>/knowledge/<role>/<topic>.md`, one file per topic. Each role reads its own. If two
roles need the same fact, each has a note about it.

A role that plans may read and write the notes of every role. The person may too, and may
put files there. A file whose name is not a valid topic is listed with
what to do about it.
