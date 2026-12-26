// Runs inside Pi, as an extension Harnex brings along. It gives Pi the tools of the team and the
// shared provider, and lets the person decide where Pi itself would not ask.
const read = (name) => { try { return JSON.parse(process.env[name] ?? 'null') } catch { return null } }

export default function harnex(pi) {
  const tools = read('HARNEX_TOOLS')
  if (tools) pi.registerMcpServer('harnex', { url: tools.url, headers: { Authorization: `Bearer ${tools.token}` }, exposure: 'direct', description: 'Talk to the other agents and to the person, share files and use the browser.' })

  const provider = read('HARNEX_PROVIDER')
  if (provider?.model) {
    pi.registerProvider('harnex', {
      name: provider.name, baseUrl: provider.baseUrl, api: provider.api, apiKey: '$HARNEX_PROVIDER_KEY',
      models: [{ id: provider.model, name: provider.model, reasoning: false, input: ['text', 'image'], cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 }, contextWindow: 128000, maxTokens: 16384 }],
    })
  }

  // Reading is asked about only outside of the project, and Harnex' own tools check for themselves.
  const KINDS = { bash: 'execute', edit: 'edit', write: 'edit', read: 'read', grep: 'search', find: 'search', ls: 'search', 'web-fetch': 'fetch' }
  pi.on('tool_call', async (event, ctx) => {
    if (event.toolName.startsWith('mcp__harnex__')) return
    const what = { id: event.toolCallId, name: event.toolName, kind: KINDS[event.toolName] ?? 'other', input: event.input }
    const yes = await ctx.ui.confirm('harnex', JSON.stringify(what))
    if (!yes) return { block: true, reason: 'The person does not want that.' }
  })
}
