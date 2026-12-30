// The hooks of Agent Clockwork for OpenCode 2, which has no commands as hooks. `cwk`
// names this folder to it at the start. The plugin decides nothing: it asks `cwk`,
// tells the agent the answer, sets the model that the settings of the board name, and
// sends the prompt where an earlier conversation goes on.
import { spawn } from "node:child_process"
import { homedir } from "node:os"
import { resolve as fullPath } from "node:path"

const TIMEOUT = 10_000

// How long the models of a provider may take to load.
const LOADING_TIME = 30_000

// Names the conversation that got its prompt, which is sent once. OpenCode may load the
// plugin again, and an OpenCode that the agent starts has the same settings: it inherits
// this too.
const SENT = "CWK_PROMPT_SENT"

/** Ask `cwk` about a moment, and return what it prints. */
function ask(moment, payload) {
  const words = ["--board", process.env.CWK_BOARD, "hook", moment, "--agent", "opencode"]
  return new Promise((resolve, reject) => {
    const program = spawn("cwk", words)
    // Not until `close`: a program that `cwk` left behind would hold that up.
    const timer = setTimeout(() => {
      program.kill()
      reject(new Error(`cwk hook ${moment} did not answer in ${TIMEOUT / 1000} seconds`))
    }, TIMEOUT)
    let printed = ""
    let complaint = ""
    program.stdout.setEncoding("utf8")
    program.stderr.setEncoding("utf8")
    program.stdout.on("data", (text) => (printed += text))
    program.stderr.on("data", (text) => (complaint += text))
    program.on("error", (error) => {
      clearTimeout(timer)
      reject(error)
    })
    program.on("close", (code) => {
      clearTimeout(timer)
      if (code === 0) resolve(printed.trim())
      else reject(new Error(complaint.trim() || `cwk hook ${moment} ended with ${code}`))
    })
    program.stdin.on("error", () => {})
    program.stdin.end(JSON.stringify(payload))
  })
}

/** Return the folder where a command will run. The session may have moved to another. */
async function folderOf(ctx, sessionID, workdir) {
  const session = await ctx.session.get({ sessionID })
  const typed = (workdir ?? "").replace(/^~(?=\/|$)/, homedir())
  return fullPath(session.location.directory, typed)
}

export default {
  id: "agent-clockwork",
  async setup(ctx) {
    // A server that windows share may have been started by an agent, and has its marks
    // then. The rules of that agent are not for the other windows.
    if (!process.env.CWK_BOARD || process.argv.includes("--service")) return
    const configured = new Set()
    const reported = new Set()
    const shortened = new Set()

    await ctx.tool.hook("execute.before", async (event) => {
      if (event.tool !== "shell") return
      const { command, workdir: typed } = event.input ?? {}
      let refusal
      try {
        if (typeof command !== "string") throw new Error("the call has no command")
        const workdir = await folderOf(ctx, event.sessionID, typed)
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
      const session = await ctx.session.get({ sessionID: id })
      if (!session.parentID) await setModel(ctx, session)
      configured.add(id)
    })

    await ctx.session.hook("compaction", (event) => {
      shortened.add(event.sessionID)
    })

    await ctx.session.hook("experimental.step", async (event) => {
      const id = event.sessionID
      const isShortened = shortened.delete(id)
      if (reported.has(id) && !isShortened) return
      const session = await ctx.session.get({ sessionID: id })
      const payload = { sessionID: id, parentID: session.parentID, isShortened }
      let text
      try {
        text = await ask("started", payload)
        reported.add(id)
      } catch (error) {
        // It is asked again before the next step.
        if (isShortened) shortened.add(id)
        text = `cwk was not told about this conversation: ${error.message}`
      }
      if (text) event.messages.push({ text, description: "Agent Clockwork" })
    })

    // Not awaited: a session takes no prompt until its plugins are set up.
    const { resumed } = ctx.options ?? {}
    if (resumed && process.env[SENT] !== resumed.sessionID) {
      process.env[SENT] = resumed.sessionID
      goOn(ctx, resumed).catch((error) => console.error(`agent-clockwork: ${error.message}`))
    }
  },
}

/** Send the prompt to an earlier conversation, once its model can be used. */
async function goOn(ctx, { sessionID, text }) {
  const wanted = ctx.options.model ?? (await ctx.session.get({ sessionID })).model
  const isLoaded = async () => {
    const { data } = await ctx.model.list()
    return data.some((model) => model.providerID === wanted.providerID && model.id === wanted.id)
  }
  const end = Date.now() + LOADING_TIME
  // One that never loads is reported by OpenCode in the window, as the answer.
  while (wanted && Date.now() < end && !(await isLoaded().catch(() => false))) {
    await new Promise((resolve) => setTimeout(resolve, 200))
  }
  await ctx.session.prompt({ sessionID, text })
}

/** Set the model and the effort of the settings, which the window may have changed. */
async function setModel(ctx, session) {
  const { model, effort } = ctx.options ?? {}
  const current = session.model
  // Without a model in the settings it is the one that the window has chosen.
  const { providerID, id } = model ?? current ?? {}
  if (!id) return
  const isSame = current?.providerID === providerID && current?.id === id
  if (isSame && (!effort || current.variant === effort)) return
  const wanted = { providerID, id, ...(effort && { variant: effort }) }
  await ctx.session.switchModel({ sessionID: session.id, model: wanted })
}
