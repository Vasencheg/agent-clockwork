---
{
  "id": "peb-x1",
  "title": "T",
  "role": "esp32-app",
  "kind": "doc",
  "stage": "wont-fix",
  "priority": "urgent",
  "added": "1970-01-01T00:00:00.001+00:00",
  "created-by": {
    "role": "esp32-app"
  },
  "steps": [
    {
      "commit": "c1",
      "said": "m"
    }
  ],
  "agents-lost": 1,
  "sent-back": 2,
  "put-to-person": 1,
  "built-on": [
    {
      "task": "peb-1",
      "name": "a",
      "round": 3,
      "value": "a \"b\" \\ \u0001\t é  😀/x",
      "by": "code",
      "source": "make",
      "commit": "abc1234"
    },
    {
      "task": "peb-1",
      "name": "b",
      "value": "v",
      "by": "hand",
      "source": "ann"
    }
  ],
  "conversation": {
    "name": "s",
    "with": "agy",
    "begun-after": 1,
    "rules": "r"
  },
  "agent-started": true,
  "parent": "peb-1",
  "branch": "feat/ü",
  "provides": [
    {
      "name": "a",
      "type": "list[file]",
      "delivered": {
        "value": "a \"b\" \\ \u0001\t é  😀/x",
        "by": "code",
        "source": "make",
        "commit": "abc1234"
      }
    },
    {
      "name": "v",
      "type": "verdict",
      "delivered": {
        "value": "pass",
        "by": "outside",
        "source": "bench"
      }
    }
  ],
  "requires": [
    {
      "task": "peb-1",
      "name": "a"
    }
  ],
  "resources": [
    "bench"
  ],
  "question": {
    "text": "Merge?\n\nNow",
    "to": null,
    "merge": {
      "branch": "a",
      "commit": "cccccccccccccccccccccccccccccccccccccccc",
      "into": "main"
    },
    "answer": "Yes",
    "agreed": true,
    "answered-by": {
      "person": "ann"
    }
  }
}
---

- a
- b

  c
