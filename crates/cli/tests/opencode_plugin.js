// Loads the plugin for OpenCode as OpenCode does, plays one act, and prints what came
// of it as JSON. `opencode_plugin.rs` starts it with the plugin, the act and its words.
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
    list: async () => ({ data: isLoaded++ ? [options.model] : [] }),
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

await (await import(plugin)).default.setup(ctx)
for (const call of calls) {
  const event = { sessionID: "ses_one", messages: [], ...call }
  try {
    await hooks[act]?.(event)
    answers.push(event.messages.map((message) => message.text).join("\n"))
  } catch (error) {
    answers.push(`refused: ${error.message}`)
  }
}
if (options.resumed) {
  await (await import(plugin)).default.setup(ctx)
  await new Promise((resolve) => setTimeout(resolve, 500))
}
console.log(JSON.stringify({ hooks: Object.keys(hooks), answers, switched, sent }))
