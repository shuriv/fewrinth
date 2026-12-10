<script setup lang="ts">
import { FolderOpenIcon, ServerIcon, SpinnerIcon, UploadIcon } from '@modrinth/assets'
import {
	Button,
	Checkbox,
	Combobox,
	defineMessages,
	injectNotificationManager,
	Input,
	NewModal,
	useFormatBytes,
	useVIntl,
} from '@modrinth/ui'
import { open, save } from '@tauri-apps/plugin-dialog'
import { computed, ref } from 'vue'

import { highlightInFolder } from '@/helpers/utils'
import {
	exportServerPack,
	previewServerExport,
	type ServerExportPreview,
} from '@/platform/app-lib/fewrinth/commands'

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const formatBytes = useFormatBytes()

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const loading = ref(false)
const exporting = ref(false)
const preview = ref<ServerExportPreview | null>(null)
const selectedModPaths = ref<Set<string>>(new Set())
const includeConfigs = ref(true)
const includeWorld = ref<string>('')
const asZip = ref(true)
const ramGb = ref(4)
const serverPort = ref(25565)
const acceptEula = ref(true)
const motd = ref('Fewrinth Minecraft Server')

const clientOnlyCount = computed(
	() => preview.value?.mods.filter((m) => m.side === 'client_only').length ?? 0,
)
const worldOptions = computed(() => [
	{ value: '', label: formatMessage(messages.noWorld) },
	...(preview.value?.worlds.map((w) => ({ value: w, label: w })) ?? []),
])

async function show(instanceId: string) {
	preview.value = null
	loading.value = true
	modal.value?.show()
	try {
		const data = await previewServerExport(instanceId)
		preview.value = data
		selectedModPaths.value = new Set(
			data.mods.filter((m) => m.includedByDefault).map((m) => m.filePath),
		)
		includeConfigs.value = data.hasConfigDir
		includeWorld.value = ''
		motd.value = `${data.instanceName} Server`
	} catch (error) {
		handleError(error as Error)
	} finally {
		loading.value = false
	}
}

function toggleMod(filePath: string, checked: boolean) {
	const next = new Set(selectedModPaths.value)
	if (checked) next.add(filePath)
	else next.delete(filePath)
	selectedModPaths.value = next
}

async function runExport() {
	if (!preview.value || exporting.value) return
	const safeName = preview.value.instanceName.replace(/[<>:"/\\|?*]/g, '_').trim() || 'server-pack'

	const destination = asZip.value
		? await save({
				defaultPath: `${safeName}-server.zip`,
				filters: [{ name: 'Server Pack ZIP', extensions: ['zip'] }],
			}).catch(handleError)
		: await open({
				directory: true,
				multiple: false,
			}).catch(handleError)

	if (!destination || Array.isArray(destination)) return

	exporting.value = true
	try {
		const result = await exportServerPack(preview.value.instanceId, {
			outputPath: destination,
			asZip: asZip.value,
			includedModPaths: [...selectedModPaths.value],
			includeConfigs: includeConfigs.value,
			includeWorld: includeWorld.value || null,
			ramGb: Number(ramGb.value) || 4,
			acceptEula: acceptEula.value,
			serverPort: Number(serverPort.value) || 25565,
			motd: motd.value,
		})
		addNotification({
			type: 'success',
			title: formatMessage(messages.exportedTitle),
			text: formatMessage(messages.exportedText, {
				mods: result.modsExported,
				configs: result.configsExported,
			}),
		})
		void highlightInFolder(result.outputPath).catch(() => {})
		modal.value?.hide()
	} catch (error) {
		handleError(error as Error)
	} finally {
		exporting.value = false
	}
}

defineExpose({ show })

const messages = defineMessages({
	header: { id: 'app.server-export.header', defaultMessage: 'Export Server Pack — {name}' },
	summary: {
		id: 'app.server-export.summary',
		defaultMessage:
			'{included} of {total} mod(s) selected · {clientOnly} client-only mod(s) auto-excluded',
	},
	clientOnlyBadge: { id: 'app.server-export.client-only', defaultMessage: 'Client-only' },
	serverBadge: { id: 'app.server-export.server-ok', defaultMessage: 'Server' },
	includeConfigs: {
		id: 'app.server-export.include-configs',
		defaultMessage: 'Include config/ folder',
	},
	includeWorld: {
		id: 'app.server-export.include-world',
		defaultMessage: 'Bundle world (optional)',
	},
	noWorld: { id: 'app.server-export.no-world', defaultMessage: 'Do not bundle a world' },
	exportFormatZip: {
		id: 'app.server-export.as-zip',
		defaultMessage: 'Export as .zip archive (unchecked = export to folder)',
	},
	acceptEula: {
		id: 'app.server-export.accept-eula',
		defaultMessage: 'Generate eula.txt with eula=true',
	},
	ramLabel: { id: 'app.server-export.ram', defaultMessage: 'RAM (GB)' },
	portLabel: { id: 'app.server-export.port', defaultMessage: 'Port' },
	motdLabel: { id: 'app.server-export.motd', defaultMessage: 'MOTD' },
	exportButton: { id: 'app.server-export.button', defaultMessage: 'Export server pack' },
	exportedTitle: { id: 'app.server-export.done.title', defaultMessage: 'Server pack exported' },
	exportedText: {
		id: 'app.server-export.done.text',
		defaultMessage: 'Exported {mods} mod(s), {configs} config(s), start.bat and start.sh.',
	},
})
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header, { name: preview?.instanceName ?? '' })"
		width="740px"
		max-width="min(780px, 94vw)"
	>
		<div v-if="loading" class="flex items-center justify-center py-12">
			<SpinnerIcon class="size-6 text-brand motion-safe:animate-spin" />
		</div>
		<div v-else-if="preview" class="flex flex-col gap-4">
			<div class="flex flex-wrap items-center justify-between gap-2 text-xs text-secondary">
				<span class="font-medium text-primary">
					{{
						formatMessage(messages.summary, {
							included: selectedModPaths.size,
							total: preview.mods.length,
							clientOnly: clientOnlyCount,
						})
					}}
				</span>
				<span class="rounded-full bg-surface-4 px-2.5 py-0.5 capitalize text-contrast">
					{{ preview.loader }} · {{ preview.gameVersion }}
				</span>
			</div>

			<div
				class="flex max-h-56 flex-col gap-1.5 overflow-y-auto rounded-2xl border border-solid border-surface-5 bg-surface-3 p-2.5"
			>
				<label
					v-for="mod in preview.mods"
					:key="mod.filePath"
					class="flex cursor-pointer items-center justify-between gap-2 rounded-xl bg-surface-2 px-3 py-2 text-xs"
				>
					<div class="flex min-w-0 items-center gap-2.5">
						<Checkbox
							:model-value="selectedModPaths.has(mod.filePath)"
							@update:model-value="(val: boolean) => toggleMod(mod.filePath, val)"
						/>
						<div class="flex min-w-0 flex-col">
							<span class="truncate font-semibold text-contrast">{{ mod.title }}</span>
							<span class="truncate text-[11px] text-secondary">
								{{ mod.fileName }} · {{ formatBytes(mod.size) }} · {{ mod.reason }}
							</span>
						</div>
					</div>
					<span
						class="shrink-0 rounded-full px-2 py-0.5 text-[10px] font-semibold"
						:class="
							mod.side === 'client_only'
								? 'bg-orange/20 text-orange'
								: 'bg-highlight-green text-green'
						"
					>
						{{
							formatMessage(
								mod.side === 'client_only' ? messages.clientOnlyBadge : messages.serverBadge,
							)
						}}
					</span>
				</label>
			</div>

			<div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
				<div class="flex flex-col gap-1">
					<span class="text-xs font-semibold text-secondary">{{
						formatMessage(messages.ramLabel)
					}}</span>
					<Input v-model="ramGb" type="number" min="1" max="64" />
				</div>
				<div class="flex flex-col gap-1">
					<span class="text-xs font-semibold text-secondary">{{
						formatMessage(messages.portLabel)
					}}</span>
					<Input v-model="serverPort" type="number" min="1024" max="65535" />
				</div>
				<div class="flex flex-col gap-1">
					<span class="text-xs font-semibold text-secondary">{{
						formatMessage(messages.motdLabel)
					}}</span>
					<Input v-model="motd" type="text" />
				</div>
			</div>

			<div v-if="preview.worlds.length > 0" class="flex flex-col gap-1">
				<span class="text-xs font-semibold text-secondary">
					{{ formatMessage(messages.includeWorld) }}
				</span>
				<Combobox v-model="includeWorld" :options="worldOptions" />
			</div>

			<div
				class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3.5 text-sm"
			>
				<label
					v-if="preview.hasConfigDir"
					class="flex cursor-pointer items-center gap-2 text-primary"
				>
					<Checkbox v-model="includeConfigs" />
					<span>{{ formatMessage(messages.includeConfigs) }}</span>
				</label>
				<label class="flex cursor-pointer items-center gap-2 text-primary">
					<Checkbox v-model="asZip" />
					<span>{{ formatMessage(messages.exportFormatZip) }}</span>
				</label>
				<label class="flex cursor-pointer items-center gap-2 text-primary">
					<Checkbox v-model="acceptEula" />
					<span>{{ formatMessage(messages.acceptEula) }}</span>
				</label>
			</div>

			<div class="flex justify-end">
				<Button type="colored" color="brand" :disabled="exporting" @click="runExport">
					<SpinnerIcon v-if="exporting" class="motion-safe:animate-spin" />
					<UploadIcon v-else-if="asZip" />
					<FolderOpenIcon v-else />
					<ServerIcon v-if="!exporting" class="hidden" />
					{{ formatMessage(messages.exportButton) }}
				</Button>
			</div>
		</div>
	</NewModal>
</template>
