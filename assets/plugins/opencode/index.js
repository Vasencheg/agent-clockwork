// The hooks of Agent Clockwork for OpenCode 2, which has no commands as hooks. `cwk`
// names this folder to it at the start. The plugin decides nothing: it asks `cwk`,
// tells the agent the answer, and sets the model that the settings of the board name.
import { spawn } from "node:child_process"

const TIMEOUT = 10_000

/** Ask `cwk` about a moment, and return what it prints. */
function ask(moment, payload) {
  const words = ["--board", process.env.CWK_BOARD, "hook", moment, "--agent", "opencode"]
  return new Promise((resolve, reject) => {
    const program = spawn("cwk", words, { timeout: TIMEOUT })
    let printed = ""
    let complaint = ""
    program.stdout.on("data", (text) => (printed += text))
    program.stderr.on("data", (text) => (complaint += text))
    program.on("error", reject)
    program.on("close", (code) => {
      if (code === 0) resolve(printed.trim())
      else reject(new Error(complaint.trim() || `cwk hook ${moment} ended with ${code}`))
    })
    program.stdin.on("error", () => {})
    program.stdin.end(JSON.stringify(payload))
  })
}

export default {
  id: "agent-clockwork",
  async setup(ctx) {
    // A server that windows share may have been started by an agent, and has its marks
    // then. The rules of that agent are not for the other windows.
    if (!process.env.CWK_BOARD || !process.argv.includes("--stdio")) return
    const configured = new Set()
    const reported = new Set()
    const shortened = new Set()

    await ctx.tool.hook("execute.before", async (event) => {
      if (event.tool !== "shell") return
      const { command, workdir } = event.input ?? {}
      let refusal
      try {
        refusal = await ask("before-command", { command, workdir })
      } catch (error) {
        throw new Error(`cwk did not say whether this may run, so it was not run: ${error.message}`)
      }
      if (refusal) throw new Error(refusal)
    })

    // Before the work on the first message: the model of a step is chosen ahead of it.
    await ctx.session.hook("prompt", async (event) => {
      const id = event.sessionID
      if (configured.has(id)) return
      configured.add(id)
      const session = await ctx.session.get({ sessionID: id })
      if (!session.parentID) await setModel(ctx, session)
    })

    await ctx.session.hook("compaction", (event) => {
      shortened.add(event.sessionID)
    })

    await ctx.session.hook("experimental.step", async (event) => {
      const id = event.sessionID
      const isShortened = shortened.delete(id)
      if (reported.has(id) && !isShortened) return
      const session = await ctx.session.get({ sessionID: id })
      reported.add(id)
      const payload = { sessionID: id, parentID: session.parentID, isShortened }
      const text = await ask("started", payload).catch((error) => error.message)
      if (text) event.messages.push({ text, description: "Agent Clockwork" })
    })
  },
}

/** Set the model and the effort of the settings, which the window may have changed. */
async function setModel(ctx, session) {
  const { providerID, id, variant } = ctx.options ?? {}
  if (!id) return
  const current = session.model
  const isSame = current?.providerID === providerID && current?.id === id
  if (isSame && (!variant || current.variant === variant)) return
  await ctx.session.switchModel({ sessionID: session.id, model: { providerID, id, variant } })
}
