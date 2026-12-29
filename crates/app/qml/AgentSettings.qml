import QtQuick
import Mailbox

// The window's side of the agents' settings tools (docs/adr/0023). QtCore Settings keeps its
// values in memory, so an agent never writes the settings file: it asks the window, which
// changes the same Settings objects that Settings uses, and the window shows the change at once.
// Requests come from `Agents.windowRequested`; each gets one answer, `Agents.answerWindow`.
//     AgentSettings { source: window.mailOpen ? Agents : null; stores: ({ appearance: … }) }
// Ops: `read` { keys: [[category, name]] } → { values }, `write` { values: [[category, name,
// value]] } → { before }, `themes` (the theme files changed) → {}.
QtObject {
    id: root

    // Agents, once the mail store is open.
    property QtObject source: null
    // category → the window's Settings object of that category.
    property var stores: ({})
    // After a write, for the side effects that a Settings page does next to its own write.
    signal written(string category, string name, var value)
    // After a request's writes, once per category: pages that keep their own copy read again.
    signal changed(string category)

    property SettingsMiscCore core: SettingsMiscCore { id: coreObject }

    function store(category) {
        const error = String(core.agentStoreError(category, JSON.stringify(Object.keys(stores))))
        if (error !== "") throw new Error(error)
        return stores[category]
    }
    // A declared property is the live value; any other key is read from the file's cache.
    function read(category, name) {
        const s = store(category)
        const plan = JSON.parse(core.agentReadPlan(category, name, name in s, JSON.stringify(Object.keys(stores))))
        if (plan.error !== undefined) throw new Error(plan.error)
        const value = plan.source === "property" ? s[name] : s.value(name, null)
        return value === undefined ? null : value
    }
    function applyAgentWrite(plan) {
        const before = []
        for (const item of plan.beforeReads) before.push(read(item.category, item.name))
        for (const item of plan.writes) {
            const s = store(item.category)
            if (item.name in s) s[item.name] = item.value
            // Written at once: the composer and the other Settings objects read the file.
            s.setValue(item.name, item.value)
            root.written(item.category, item.name, item.value)
        }
        for (const category of plan.changed) root.changed(category)
        return before
    }
    function write(values) {
        const plan = JSON.parse(core.agentWritePlan(JSON.stringify(values ?? null), JSON.stringify(Object.keys(stores))))
        if (plan.error !== undefined) throw new Error(plan.error)
        return applyAgentWrite(plan)
    }
    function run(op, args) {
        const plan = JSON.parse(core.agentRunPlan(op, JSON.stringify(args ?? null), JSON.stringify(Object.keys(stores))))
        if (plan.error !== undefined) throw new Error(plan.error)
        if (plan.op === "themes") {
            Themes.reload()
            return {}
        }
        if (plan.op === "read") {
            const values = []
            for (const item of plan.reads) values.push(read(item.category, item.name))
            return { values: values }
        }
        return { before: applyAgentWrite(plan) }
    }

    readonly property Connections _requests: Connections {
        target: root.source
        function onWindowRequested(request, op, args) {
            let answer
            try { answer = { ok: root.run(op, JSON.parse(args)) } }
            catch (e) { answer = { error: String(e.message ?? e) } }
            root.source.answerWindow(request, JSON.stringify(answer))
        }
    }
}
