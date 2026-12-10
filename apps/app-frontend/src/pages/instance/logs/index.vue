<template>
	<div class="flex flex-col gap-3 h-full">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<div
				class="inline-flex flex-wrap items-center gap-1 rounded-full border border-solid border-surface-5 bg-surface-3 p-1"
			>
				<button
					v-for="chip in levelFilterChips"
					:key="chip.id"
					type="button"
					class="cursor-pointer rounded-full border-0 px-2.5 py-1 text-xs font-semibold transition-colors tabular-nums"
					:class="
						levelFilter === chip.id
							? chip.activeClass
							: 'bg-transparent text-secondary hover:text-contrast'
					"
					@click="levelFilter = chip.id"
				>
					{{ chip.label }}<template v-if="chip.count > 0"> ({{ chip.count }})</template>
				</button>
			</div>

			<div class="flex flex-wrap items-center gap-2">
				<Button size="sm" type="outlined" @click="openBisect">
					<BugIcon aria-hidden="true" />
					{{ formatMessage(messages.modBisect) }}
				</Button>
				<Button size="sm" @click="openCrashDiagnostics">
					<WrenchIcon aria-hidden="true" />
					{{ formatMessage(messages.analyzeCrash) }}
				</Button>
			</div>
		</div>

		<div
			v-if="detectedMods.length > 0"
			class="flex flex-wrap items-center gap-1.5 rounded-xl border border-solid border-orange/30 bg-orange/10 px-3 py-2 text-xs"
		>
			<span class="font-semibold text-contrast">
				{{ formatMessage(messages.detectedModsLabel) }}
			</span>
			<button
				v-for="mod in detectedMods"
				:key="mod"
				type="button"
				class="cursor-pointer rounded-lg border border-solid border-surface-5 bg-surface-2 px-2 py-0.5 font-mono text-[11px] font-medium text-brand hover:bg-surface-4"
				@click="jumpToMod(mod)"
			>
				{{ mod }}
			</button>
		</div>

		<ConsolePageLayout />
		<CrashDiagnosticsModal ref="crashModal" />
		<ModBisectModal ref="bisectModal" />
	</div>
</template>

<script setup>
import { BugIcon, WrenchIcon } from '@modrinth/assets'
import {
	Button,
	ConsolePageLayout,
	defineMessages,
	injectModrinthClient,
	injectNotificationManager,
	provideConsoleManager,
	useVIntl,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref, shallowRef, triggerRef, watch, watchEffect } from 'vue'
import { useRouter } from 'vue-router'

import { useAppEvent } from '@/composables/use-app-event'
import { useInstanceConsole } from '@/composables/useInstanceConsole'
import ModBisectModal from '@/features/bisect/mod-bisect-modal.vue'
import CrashDiagnosticsModal from '@/features/crash-diagnostics/crash-diagnostics-modal.vue'
import { delete_logs_by_filename, get_output_by_filename } from '@/helpers/logs.js'

import { injectInstancePage } from '../instance-context'
import { instanceKeys } from '../query-options'

const router = useRouter()
const { formatMessage } = useVIntl()
const crashModal = ref(null)
const bisectModal = ref(null)
const levelFilter = ref('all')

const messages = defineMessages({
	analyzeCrash: {
		id: 'app.instance.logs.analyze-crash',
		defaultMessage: 'Analyze latest crash',
	},
	modBisect: {
		id: 'app.instance.logs.mod-bisect',
		defaultMessage: 'Mod Bisect',
	},
	filterAll: { id: 'app.instance.logs.filter.all', defaultMessage: 'All' },
	filterError: { id: 'app.instance.logs.filter.error', defaultMessage: 'Errors' },
	filterWarn: { id: 'app.instance.logs.filter.warn', defaultMessage: 'Warnings' },
	filterInfo: { id: 'app.instance.logs.filter.info', defaultMessage: 'Info' },
	filterChat: { id: 'app.instance.logs.filter.chat', defaultMessage: 'Chat' },
	detectedModsLabel: {
		id: 'app.instance.logs.detected-mods',
		defaultMessage: 'Mods mentioned in errors/warnings:',
	},
	liveLog: { id: 'app.instance.logs.live-log', defaultMessage: 'Live Log' },
	unknownLog: { id: 'app.instance.logs.unknown', defaultMessage: 'Unknown' },
	cannotDeleteLatest: {
		id: 'app.instance.logs.cannot-delete-latest',
		defaultMessage: 'Cannot delete latest.log while the instance is running',
	},
})

function openCrashDiagnostics() {
	void crashModal.value?.openForInstance(
		instanceId.value,
		instancePage.instance.value?.name ?? instanceId.value,
	)
}

function openBisect() {
	void bisectModal.value?.show(
		instanceId.value,
		instancePage.instance.value?.name ?? instanceId.value,
	)
}

function jumpToMod(term) {
	const cleaned = term.replace(/\.jar$/i, '').replace(/[-_]\d+[\d.\-+a-z]*$/i, '')
	void router.push({
		path: `/instance/${encodeURIComponent(instanceId.value)}`,
		query: { q: cleaned || term },
	})
}

const client = injectModrinthClient()
const { handleError } = injectNotificationManager()
const instancePage = injectInstancePage()
const instanceId = instancePage.instanceId
const {
	liveConsole,
	historicalConsole,
	hydrate,
	getHistoricalLogs,
	getHistoricalContent,
	invalidate,
	clearLive,
} = useInstanceConsole(instanceId.value)

const consoleHydrationQuery = useQuery({
	queryKey: computed(() => instanceKeys.console(instanceId.value)),
	networkMode: 'always',
	queryFn: async () => {
		await hydrate()
		return true
	},
	staleTime: 0,
	refetchOnMount: 'always',
})

await consoleHydrationQuery.suspense()

function buildLogList(rawLogs) {
	return [
		{ name: formatMessage(messages.liveLog), live: true },
		...rawLogs
			.filter(
				(log) =>
					log.filename !== 'latest_stdout.log' &&
					log.filename !== 'latest_stdout' &&
					log.filename !== 'launcher_log.txt' &&
					(log.output == null || log.output !== '') &&
					(log.filename.includes('.log') || log.filename.endsWith('.txt')),
			)
			.map((log) => ({
				...log,
				name: log.filename || formatMessage(messages.unknownLog),
			})),
	]
}

const logs = ref(buildLogList([]))
const historicalLogsQuery = useQuery({
	queryKey: computed(() => instanceKeys.logs(instanceId.value)),
	networkMode: 'always',
	queryFn: getHistoricalLogs,
	staleTime: 0,
})
watch(
	historicalLogsQuery.data,
	(allLogs) => {
		if (allLogs) logs.value = buildLogList(allLogs)
	},
	{ immediate: true },
)
watch(historicalLogsQuery.error, (error) => {
	if (error) handleError(error)
})

const selectedLogIndex = ref(0)
const isLive = computed(() => selectedLogIndex.value === 0)

const filteredLogs = computed(() =>
	instancePage.playing.value
		? logs.value.filter((l) => l.live || l.name !== 'latest.log')
		: logs.value,
)

const logSources = computed(() =>
	filteredLogs.value.map((l, i) => ({
		id: String(i),
		name: l?.name ?? `Log ${i}`,
		live: l?.live ?? false,
	})),
)

const activeConsole = computed(() => (isLive.value ? liveConsole : historicalConsole))

function classifyLogLine(line) {
	const lvl = (line.level ?? '').toLowerCase()
	const text = line.text ?? ''
	if (lvl === 'error' || lvl === 'fatal' || /\/(ERROR|FATAL)\b|Exception:|Caused by:/i.test(text)) {
		return 'error'
	}
	if (lvl === 'warn' || /\/WARN\b/i.test(text)) {
		return 'warn'
	}
	if (/\[CHAT\]/i.test(text)) {
		return 'chat'
	}
	return 'info'
}

const rawLines = computed(() => activeConsole.value.output.value)

const levelCounts = computed(() => {
	let error = 0
	let warn = 0
	let chat = 0
	for (const line of rawLines.value) {
		const kind = classifyLogLine(line)
		if (kind === 'error') error++
		else if (kind === 'warn') warn++
		else if (kind === 'chat') chat++
	}
	return { error, warn, chat }
})

const levelFilterChips = computed(() => [
	{
		id: 'all',
		label: formatMessage(messages.filterAll),
		count: 0,
		activeClass: 'bg-brand-highlight text-brand',
	},
	{
		id: 'error',
		label: formatMessage(messages.filterError),
		count: levelCounts.value.error,
		activeClass: 'bg-highlight-red text-brand-red',
	},
	{
		id: 'warn',
		label: formatMessage(messages.filterWarn),
		count: levelCounts.value.warn,
		activeClass: 'bg-orange/20 text-orange',
	},
	{
		id: 'info',
		label: formatMessage(messages.filterInfo),
		count: 0,
		activeClass: 'bg-surface-5 text-contrast',
	},
	{
		id: 'chat',
		label: formatMessage(messages.filterChat),
		count: levelCounts.value.chat,
		activeClass: 'bg-highlight-green text-green',
	},
])

const detectedMods = computed(() => {
	const found = new Set()
	const jarRegex = /\b([a-zA-Z0-9._-]{3,60}\.jar)\b/g
	const mixinRegex = /from mod ([a-z0-9_-]{3,40})/gi
	const lines = rawLines.value
	const start = Math.max(0, lines.length - 1200)
	for (let i = start; i < lines.length; i++) {
		const line = lines[i]
		const kind = classifyLogLine(line)
		if (kind !== 'error' && kind !== 'warn') continue
		const text = line.text ?? ''
		for (const match of text.matchAll(jarRegex)) {
			const jar = match[1]
			if (
				!/^(minecraft|lwjgl|netty|guava|gson|log4j|slf4j|asm|fabric-loader|forge|neoforge|mixin|java|client|server)/i.test(
					jar,
				)
			) {
				found.add(jar)
			}
		}
		for (const match of text.matchAll(mixinRegex)) {
			const id = match[1]
			if (id && id !== 'minecraft' && id !== 'java') {
				found.add(id)
			}
		}
		if (found.size >= 10) break
	}
	return [...found]
})

const logLines = shallowRef(rawLines.value)
watchEffect(() => {
	const all = rawLines.value
	const filter = levelFilter.value
	logLines.value = filter === 'all' ? all : all.filter((line) => classifyLogLine(line) === filter)
	triggerRef(logLines)
})

const crashAnalysis = ref(null)

async function analyseForCrash() {
	const lines = liveConsole.output.value
	if (lines.length === 0) return

	const content = lines.map((l) => l.text).join('\n')
	try {
		const data = await client.mclogs.insights_v1.analyse(content)
		if (data.analysis?.problems?.length > 0) {
			crashAnalysis.value = data
		}
	} catch {
		// Crash analysis is best-effort
	}
}

const selectedLog = computed(() => filteredLogs.value[selectedLogIndex.value])

const deleteDisabled = computed(() => {
	const log = selectedLog.value
	if (!log || log.live) return true
	return log.filename === 'latest.log' && instancePage.playing.value
})

async function deleteSelectedLog() {
	const log = selectedLog.value
	if (!log || log.live) return
	await delete_logs_by_filename(instanceId.value, log.log_type, log.filename)
	invalidate()
	const { data } = await historicalLogsQuery.refetch()
	if (data) logs.value = buildLogList(data)
	selectedLogIndex.value = 0
}

provideConsoleManager({
	logLines,
	logSources,
	activeLogSourceIndex: selectedLogIndex,
	showCommandInput: false,
	loading: ref(false),
	onClear: () => {
		if (!isLive.value) return
		void clearLive()
	},
	onDelete: deleteSelectedLog,
	deleteDisabled,
	deleteDisabledTooltip: computed(() => formatMessage(messages.cannotDeleteLatest)),
	shareDisabled: instancePage.offline,
	emptyStateType: 'instance',
	crashAnalysis,
	onDismissCrash: () => {
		crashAnalysis.value = null
	},
})

watch(selectedLogIndex, async (newIndex) => {
	if (newIndex === 0) return
	const log = filteredLogs.value[newIndex]
	if (!log) return

	const cached = getHistoricalContent(log.filename)
	if (cached) {
		historicalConsole.clear()
		historicalConsole.addLegacyLog(cached)
		return
	}

	const output = await get_output_by_filename(instanceId.value, log.log_type, log.filename).catch(
		handleError,
	)
	if (output) {
		historicalConsole.clear()
		historicalConsole.addLegacyLog(output)
	}
})

selectedLogIndex.value = 0

if (!instancePage.playing.value) {
	void analyseForCrash()
}

useAppEvent('log', (payload) => {
	if (payload.instance_id !== instanceId.value) return

	if (payload.type === 'log4j') {
		liveConsole.addLog4jEvent(payload)
	} else if (payload.type === 'legacy') {
		liveConsole.addLegacyLog(payload.message)
	}
})

useAppEvent('process', async (e) => {
	if (e.instance_id !== instanceId.value) return
	if (e.event === 'launched') {
		liveConsole.clear()
		invalidate()
		void historicalLogsQuery.refetch()
		selectedLogIndex.value = 0
	}
	if (e.event === 'finished') {
		invalidate()
		const { data } = await historicalLogsQuery.refetch()
		if (data) logs.value = buildLogList(data)
		void analyseForCrash()
	}
})
</script>
