// Loads the plugin for OpenCode as OpenCode does, plays one act, and prints what came
// of it as JSON. A call can name another act for itself. `opencode_plugin.rs` starts it with the plugin, the act and its words.
import { spawnSync } from "node:child_process"

const [plugin, act, words] = process.argv.slice(2)
const { session = {}, options = {}, calls = [] } = JSON.parse(words)
const hooks = {}
const switched = []
const sent = []
const answers = []
let isLoaded = 0
const domain = {
  hook: async (name, callback) => {
    hooks[name] = callback
  },
}
const ctx = {
  options,
  tool: domain,
  // Its models are there when they are asked for the second time.
  model: {
    list: async () => {
      if (!isLoaded++) throw new Error("not now")
      return { data: [options.model] }
    },
  },
  session: {
    ...domain,
    get: async ({ sessionID }) => ({ id: sessionID, ...session }),
    prompt: async (input) => {
      sent.push({ ...input, asked: isLoaded })
    },
    switchModel: async (input) => {
      switched.push(input.model)
      if (switched.length === 1 && options.fails) throw new Error("not now")
    },
  },
}

// The agent that started this one had a prompt of its own.
process.env.CWK_PROMPT_SENT = "ses_of_another"
await (await import(plugin)).default.setup(ctx)
for (const call of calls) {
  const event = { sessionID: "ses_one", messages: [], ...call }
  try {
    await hooks[call.act ?? act]?.(event)
    answers.push(event.messages.map((message) => message.text).join("\n"))
  } catch (error) {
    answers.push(`refused: ${error.message}`)
  }
}
if (options.resumed) {
  await (await import(plugin)).default.setup(ctx)
  await new Promise((resolve) => setTimeout(resolve, 500))
  // An OpenCode that the agent starts loads the plugin in a process of its own.
  const nested = ["-e", `import(${JSON.stringify(plugin)}).then((loaded) => loaded.default.setup({
    options: ${JSON.stringify(options)},
    tool: { hook() {} },
    model: { list: async () => ({ data: [${JSON.stringify(options.model)}] }) },
    session: { hook() {}, prompt: async () => console.log("sent again") },
  }))`]
  const printed = spawnSync(process.execPath, nested, { encoding: "utf8" })
  if (printed.stdout || printed.status !== 0) sent.push(printed)
}
console.log(JSON.stringify({ hooks: Object.keys(hooks), answers, switched, sent }))
