<script setup lang="ts">
import {
	FileCodeIcon,
	RotateCounterClockwiseIcon,
	SaveIcon,
	SearchIcon,
	SpinnerIcon,
} from '@modrinth/assets'
import {
	Button,
	defineMessages,
	injectNotificationManager,
	Input,
	NewModal,
	useFormatBytes,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref } from 'vue'

import {
	type ConfigFileEntry,
	listConfigFiles,
	readConfigFile,
	revertConfigFile,
	saveConfigFile,
} from '@/platform/app-lib/fewrinth/commands'

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const formatBytes = useFormatBytes()

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const instanceId = ref('')
const instanceName = ref('')
const files = ref<ConfigFileEntry[]>([])
const search = ref('')
const selectedPath = ref<string | null>(null)
const originalContent = ref('')
const draftContent = ref('')
const selectedHasBackup = ref(false)
const loadingList = ref(false)
const loadingFile = ref(false)
const saving = ref(false)

const filteredFiles = computed(() => {
	const q = search.value.trim().toLowerCase()
	if (!q) return files.value
	return files.value.filter((f) => f.name.toLowerCase().includes(q))
})

const isDirty = computed(
	() => selectedPath.value !== null && draftContent.value !== originalContent.value,
)
const lineCount = computed(() => (draftContent.value ? draftContent.value.split('\n').length : 0))

async function show(id: string, name?: string) {
	instanceId.value = id
	instanceName.value = name || id
	search.value = ''
	selectedPath.value = null
	originalContent.value = ''
	draftContent.value = ''
	selectedHasBackup.value = false
	loadingList.value = true
	modal.value?.show()

	try {
		files.value = await listConfigFiles(id)
		if (files.value.length > 0) {
			await openFile(files.value[0].path)
		}
	} catch (error) {
		handleError(error as Error)
	} finally {
		loadingList.value = false
	}
}

async function openFile(relPath: string) {
	if (!instanceId.value) return
	loadingFile.value = true
	selectedPath.value = relPath
	try {
		const res = await readConfigFile(instanceId.value, relPath)
		originalContent.value = res.content
		draftContent.value = res.content
		selectedHasBackup.value = res.hasBackup
	} catch (error) {
		handleError(error as Error)
	} finally {
		loadingFile.value = false
	}
}

async function saveCurrent() {
	if (!instanceId.value || !selectedPath.value || saving.value) return
	saving.value = true
	try {
		const saved = await saveConfigFile(instanceId.value, selectedPath.value, draftContent.value)
		originalContent.value = saved.content
		draftContent.value = saved.content
		selectedHasBackup.value = saved.hasBackup
		const entry = files.value.find((f) => f.path === selectedPath.value)
		if (entry) {
			entry.hasBackup = saved.hasBackup
			entry.size = saved.size
		}
		addNotification({
			type: 'success',
			title: formatMessage(messages.savedTitle),
			text: selectedPath.value,
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		saving.value = false
	}
}

async function revertCurrent() {
	if (!instanceId.value || !selectedPath.value || !selectedHasBackup.value || saving.value) return
	saving.value = true
	try {
		const restored = await revertConfigFile(instanceId.value, selectedPath.value)
		originalContent.value = restored.content
		draftContent.value = restored.content
		selectedHasBackup.value = restored.hasBackup
		const entry = files.value.find((f) => f.path === selectedPath.value)
		if (entry) entry.hasBackup = false
		addNotification({
			type: 'info',
			title: formatMessage(messages.revertedTitle),
			text: selectedPath.value,
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		saving.value = false
	}
}

function handleEditorKeydown(event: KeyboardEvent) {
	if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
		event.preventDefault()
		if (isDirty.value) void saveCurrent()
	}
}

defineExpose({ show })

const messages = defineMessages({
	header: { id: 'app.config-editor.header', defaultMessage: 'Config Editor — {name}' },
	searchPlaceholder: {
		id: 'app.config-editor.search',
		defaultMessage: 'Search config files...',
	},
	emptyConfigs: {
		id: 'app.config-editor.empty',
		defaultMessage:
			'No editable config files found in config/. Launch the instance once to generate them.',
	},
	selectPrompt: {
		id: 'app.config-editor.select',
		defaultMessage: 'Select a config file on the left to edit.',
	},
	backupBadge: { id: 'app.config-editor.backup-badge', defaultMessage: '.bak' },
	saveButton: { id: 'app.config-editor.save', defaultMessage: 'Save (Ctrl+S)' },
	revertButton: { id: 'app.config-editor.revert', defaultMessage: 'Revert backup' },
	unsavedBadge: { id: 'app.config-editor.unsaved', defaultMessage: 'Unsaved' },
	savedTitle: { id: 'app.config-editor.saved', defaultMessage: 'Config saved (.bak backup kept)' },
	revertedTitle: { id: 'app.config-editor.reverted', defaultMessage: 'Reverted from backup' },
	linesCount: { id: 'app.config-editor.lines', defaultMessage: '{count} lines' },
})
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header, { name: instanceName })"
		width="940px"
		max-width="95vw"
	>
		<div v-if="loadingList" class="flex items-center justify-center py-14">
			<SpinnerIcon class="size-6 text-brand motion-safe:animate-spin" />
		</div>
		<div
			v-else-if="files.length === 0"
			class="rounded-2xl border border-solid border-surface-5 bg-surface-3 p-8 text-center text-sm text-secondary"
		>
			{{ formatMessage(messages.emptyConfigs) }}
		</div>
		<div v-else class="grid h-[65vh] grid-cols-1 gap-3 md:grid-cols-[260px_1fr]">
			<div
				class="flex min-h-0 flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-2.5"
			>
				<Input
					v-model="search"
					:icon="SearchIcon"
					type="text"
					size="small"
					clearable
					:placeholder="formatMessage(messages.searchPlaceholder)"
				/>
				<div class="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto pr-1">
					<button
						v-for="file in filteredFiles"
						:key="file.path"
						type="button"
						class="flex cursor-pointer items-center justify-between gap-2 rounded-xl border-0 px-2.5 py-1.5 text-left text-xs transition-colors"
						:class="
							selectedPath === file.path
								? 'bg-brand-highlight font-semibold text-brand'
								: 'bg-transparent text-primary hover:bg-surface-4'
						"
						@click="openFile(file.path)"
					>
						<span class="flex min-w-0 items-center gap-1.5">
							<FileCodeIcon class="size-3.5 shrink-0 opacity-75" />
							<span class="truncate">{{ file.name }}</span>
						</span>
						<span
							v-if="file.hasBackup"
							class="shrink-0 rounded bg-surface-2 px-1 py-0.5 font-mono text-[10px] text-secondary"
						>
							{{ formatMessage(messages.backupBadge) }}
						</span>
					</button>
				</div>
			</div>

			<div
				class="flex min-h-0 flex-col gap-2.5 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3"
			>
				<template v-if="selectedPath">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<div class="flex min-w-0 items-center gap-2">
							<span class="truncate font-mono text-xs font-semibold text-contrast">
								{{ selectedPath }}
							</span>
							<span
								v-if="isDirty"
								class="rounded-full bg-orange/20 px-2 py-0.5 text-[10px] font-semibold text-orange"
							>
								{{ formatMessage(messages.unsavedBadge) }}
							</span>
						</div>
						<div class="flex items-center gap-1.5">
							<Button
								v-if="selectedHasBackup"
								type="outlined"
								size="sm"
								:disabled="saving"
								@click="revertCurrent"
							>
								<RotateCounterClockwiseIcon />
								{{ formatMessage(messages.revertButton) }}
							</Button>
							<Button
								type="colored"
								color="brand"
								size="sm"
								:disabled="!isDirty || saving"
								@click="saveCurrent"
							>
								<SpinnerIcon v-if="saving" class="motion-safe:animate-spin" />
								<SaveIcon v-else />
								{{ formatMessage(messages.saveButton) }}
							</Button>
						</div>
					</div>

					<div v-if="loadingFile" class="flex flex-1 items-center justify-center">
						<SpinnerIcon class="size-5 text-brand motion-safe:animate-spin" />
					</div>
					<textarea
						v-else
						v-model="draftContent"
						spellcheck="false"
						class="min-h-0 flex-1 resize-none rounded-xl border border-solid border-surface-5 bg-surface-2 p-3 font-mono text-xs leading-relaxed text-contrast outline-none focus:border-brand"
						@keydown="handleEditorKeydown"
					/>
					<div class="flex items-center justify-between text-[11px] text-secondary tabular-nums">
						<span>{{ formatMessage(messages.linesCount, { count: lineCount }) }}</span>
						<span>{{ formatBytes(draftContent.length) }}</span>
					</div>
				</template>
				<div v-else class="flex flex-1 items-center justify-center text-sm text-secondary">
					{{ formatMessage(messages.selectPrompt) }}
				</div>
			</div>
		</div>
	</NewModal>
</template>
