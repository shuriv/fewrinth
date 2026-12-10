<script setup lang="ts">
import { CheckIcon, CpuIcon, DownloadIcon, SparklesIcon, SpinnerIcon } from '@modrinth/assets'
import {
	Button,
	Checkbox,
	defineMessages,
	injectNotificationManager,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import { edit as editInstance, get_installed_project_ids } from '@/helpers/instance'
import type { GameInstance } from '@/helpers/types'
import { instanceKeys } from '@/pages/instance/query-options'
import { injectContentInstall } from '@/providers/content-install'

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const { install: installVersion } = injectContentInstall()
const queryClient = useQueryClient()

interface JvmPreset {
	id: string
	name: string
	description: string
	args: string[]
}

interface PerfModDef {
	projectId: string
	name: string
	role: string
}

const JVM_PRESETS: JvmPreset[] = [
	{
		id: 'zgc',
		name: 'ZGC Generational (Java 21+)',
		description: 'Sub-millisecond GC pauses — best for Minecraft 1.20.5+ on Java 21+.',
		args: [
			'-XX:+UseZGC',
			'-XX:+ZGenerational',
			'-XX:+AlwaysPreTouch',
			'-XX:+UnlockExperimentalVMOptions',
		],
	},
	{
		id: 'aikar',
		name: "Aikar's G1GC",
		description: 'Battle-tested low-stutter G1GC tuning for modded packs (Java 17/21).',
		args: [
			'-XX:+UseG1GC',
			'-XX:+ParallelRefProcEnabled',
			'-XX:MaxGCPauseMillis=200',
			'-XX:+UnlockExperimentalVMOptions',
			'-XX:+DisableExplicitGC',
			'-XX:+AlwaysPreTouch',
			'-XX:G1NewSizePercent=30',
			'-XX:G1MaxNewSizePercent=40',
			'-XX:G1HeapRegionSize=8M',
			'-XX:G1ReservePercent=20',
			'-XX:G1HeapWastePercent=5',
			'-XX:G1MixedGCCountTarget=4',
			'-XX:InitiatingHeapOccupancyPercent=15',
			'-XX:G1MixedGCLiveThresholdPercent=90',
			'-XX:G1RSetUpdatingPauseTimePercent=5',
			'-XX:SurvivorRatio=32',
			'-XX:+PerfDisableSharedMem',
			'-XX:MaxTenuringThreshold=1',
		],
	},
	{
		id: 'shenandoah',
		name: 'Shenandoah GC',
		description: 'Low-latency concurrent garbage collector for large modpacks.',
		args: ['-XX:+UseShenandoahGC', '-XX:ShenandoahGCMode=iu', '-XX:+AlwaysPreTouch'],
	},
	{
		id: 'default',
		name: 'Default (Reset flags)',
		description: 'Clears custom instance JVM launch arguments.',
		args: [],
	},
]

const FABRIC_PERF_MODS: PerfModDef[] = [
	{ projectId: 'AANobbMI', name: 'Sodium', role: 'Modern rendering engine (+2-4x FPS)' },
	{ projectId: 'gvQqBUqZ', name: 'Lithium', role: 'Game physics, AI & chunk tick optimization' },
	{ projectId: 'uXXizFIs', name: 'FerriteCore', role: 'Cuts RAM usage by 30–50%' },
	{ projectId: '5ZwdcRci', name: 'ImmediatelyFast', role: 'Optimizes HUD, entities & particles' },
	{ projectId: 'NNAgCjsB', name: 'Entity Culling', role: 'Skips rendering hidden entities' },
	{ projectId: 'nmDcB62a', name: 'ModernFix', role: 'Faster startup & memory fixes' },
]

const FORGE_PERF_MODS: PerfModDef[] = [
	{ projectId: 'sk9rgfiA', name: 'Embeddium', role: 'Sodium port for Forge / NeoForge' },
	{ projectId: 'uXXizFIs', name: 'FerriteCore', role: 'Cuts RAM usage by 30–50%' },
	{ projectId: 'nmDcB62a', name: 'ModernFix', role: 'Faster startup & memory fixes' },
	{ projectId: 'NNAgCjsB', name: 'Entity Culling', role: 'Skips rendering hidden entities' },
	{ projectId: '5ZwdcRci', name: 'ImmediatelyFast', role: 'Optimizes HUD, entities & particles' },
]

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const currentInstance = ref<GameInstance | null>(null)
const installedIds = ref<Set<string>>(new Set())
const selectedModIds = ref<Set<string>>(new Set())
const applyingPreset = ref<string | null>(null)
const installingMods = ref(false)
const activePresetId = ref<string | null>(null)

const recommendedMods = computed(() => {
	const loader = currentInstance.value?.loader?.toLowerCase() ?? 'vanilla'
	if (loader === 'fabric' || loader === 'quilt') return FABRIC_PERF_MODS
	if (loader === 'forge' || loader === 'neoforge') return FORGE_PERF_MODS
	return []
})

async function show(instance: GameInstance) {
	currentInstance.value = instance
	activePresetId.value = null
	modal.value?.show()

	try {
		const ids = await get_installed_project_ids(instance.id)
		installedIds.value = new Set(ids)
	} catch {
		installedIds.value = new Set()
	}

	const nextSelected = new Set<string>()
	for (const mod of recommendedMods.value) {
		if (!installedIds.value.has(mod.projectId)) {
			nextSelected.add(mod.projectId)
		}
	}
	selectedModIds.value = nextSelected
}

function toggleModSelection(projectId: string, checked: boolean) {
	const next = new Set(selectedModIds.value)
	if (checked) next.add(projectId)
	else next.delete(projectId)
	selectedModIds.value = next
}

async function applyJvmPreset(preset: JvmPreset) {
	if (!currentInstance.value || applyingPreset.value) return
	applyingPreset.value = preset.id
	try {
		await editInstance(currentInstance.value.id, {
			extra_launch_args: preset.args,
		})
		activePresetId.value = preset.id
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		addNotification({
			type: 'success',
			title: formatMessage(messages.jvmAppliedTitle),
			text: preset.name,
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		applyingPreset.value = null
	}
}

async function installSelectedMods() {
	if (!currentInstance.value || installingMods.value || selectedModIds.value.size === 0) return
	installingMods.value = true
	const inst = currentInstance.value
	let installedCount = 0

	try {
		for (const projectId of selectedModIds.value) {
			await new Promise<void>((resolve) => {
				installVersion(
					projectId,
					null,
					inst.id,
					'OptimizationPreset',
					(versionId) => {
						if (versionId) {
							installedCount++
							const nextInst = new Set(installedIds.value)
							nextInst.add(projectId)
							installedIds.value = nextInst
							const nextSel = new Set(selectedModIds.value)
							nextSel.delete(projectId)
							selectedModIds.value = nextSel
						}
						resolve()
					},
					undefined,
					{
						preferredLoader: inst.loader,
						preferredGameVersion: inst.game_version,
					},
				).catch(() => resolve())
			})
		}
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		addNotification({
			type: 'success',
			title: formatMessage(messages.modsInstalledTitle),
			text: formatMessage(messages.modsInstalledText, { count: installedCount }),
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		installingMods.value = false
	}
}

defineExpose({ show })

const messages = defineMessages({
	header: { id: 'app.optimization.header', defaultMessage: 'Optimization & JVM Presets — {name}' },
	jvmTitle: { id: 'app.optimization.jvm.title', defaultMessage: 'JVM Garbage Collector Presets' },
	jvmDesc: {
		id: 'app.optimization.jvm.description',
		defaultMessage: 'Apply proven JVM flags to minimize lag spikes and frame stutters.',
	},
	applyButton: { id: 'app.optimization.apply', defaultMessage: 'Apply' },
	appliedBadge: { id: 'app.optimization.applied', defaultMessage: 'Applied' },
	modsTitle: {
		id: 'app.optimization.mods.title',
		defaultMessage: '1-Click Performance Mod Pack ({loader} {version})',
	},
	modsVanillaNotice: {
		id: 'app.optimization.mods.vanilla',
		defaultMessage:
			'Switch this instance to Fabric, NeoForge, Forge, or Quilt to install performance mods.',
	},
	installedBadge: { id: 'app.optimization.mods.installed', defaultMessage: 'Installed' },
	installModsButton: {
		id: 'app.optimization.mods.install',
		defaultMessage: 'Install {count} selected mod(s)',
	},
	jvmAppliedTitle: {
		id: 'app.optimization.jvm.applied-toast',
		defaultMessage: 'JVM preset applied',
	},
	modsInstalledTitle: {
		id: 'app.optimization.mods.installed-toast',
		defaultMessage: 'Optimization mods installed',
	},
	modsInstalledText: {
		id: 'app.optimization.mods.installed-text',
		defaultMessage: 'Installed {count} optimization mod(s).',
	},
})
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header, { name: currentInstance?.name ?? '' })"
		width="720px"
		max-width="min(760px, 94vw)"
	>
		<div v-if="currentInstance" class="flex flex-col gap-5">
			<section class="flex flex-col gap-2.5">
				<div class="flex flex-col gap-0.5">
					<h3 class="m-0 flex items-center gap-2 text-sm font-semibold text-contrast">
						<CpuIcon class="size-4 text-brand" />
						{{ formatMessage(messages.jvmTitle) }}
					</h3>
					<p class="m-0 text-xs text-secondary">{{ formatMessage(messages.jvmDesc) }}</p>
				</div>
				<div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
					<div
						v-for="preset in JVM_PRESETS"
						:key="preset.id"
						class="flex flex-col justify-between gap-2 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3.5"
					>
						<div class="flex flex-col gap-1">
							<span class="text-sm font-semibold text-contrast">{{ preset.name }}</span>
							<span class="text-xs leading-relaxed text-secondary">{{ preset.description }}</span>
						</div>
						<div class="flex justify-end pt-1">
							<Button
								size="sm"
								:type="activePresetId === preset.id ? 'colored' : 'outlined'"
								:color="activePresetId === preset.id ? 'green' : 'brand'"
								:disabled="applyingPreset !== null"
								@click="applyJvmPreset(preset)"
							>
								<SpinnerIcon v-if="applyingPreset === preset.id" class="motion-safe:animate-spin" />
								<CheckIcon v-else-if="activePresetId === preset.id" />
								{{
									formatMessage(
										activePresetId === preset.id ? messages.appliedBadge : messages.applyButton,
									)
								}}
							</Button>
						</div>
					</div>
				</div>
			</section>

			<section class="flex flex-col gap-2.5">
				<h3 class="m-0 flex items-center gap-2 text-sm font-semibold text-contrast">
					<SparklesIcon class="size-4 text-brand" />
					{{
						formatMessage(messages.modsTitle, {
							loader: currentInstance.loader,
							version: currentInstance.game_version,
						})
					}}
				</h3>

				<div
					v-if="recommendedMods.length === 0"
					class="rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4 text-xs text-secondary"
				>
					{{ formatMessage(messages.modsVanillaNotice) }}
				</div>

				<template v-else>
					<div class="flex flex-col gap-1.5">
						<label
							v-for="mod in recommendedMods"
							:key="mod.projectId"
							class="flex cursor-pointer items-center justify-between gap-3 rounded-xl border border-solid border-surface-5 bg-surface-3 px-3.5 py-2.5"
						>
							<div class="flex items-center gap-2.5">
								<Checkbox
									:model-value="
										installedIds.has(mod.projectId) || selectedModIds.has(mod.projectId)
									"
									:disabled="installedIds.has(mod.projectId) || installingMods"
									@update:model-value="(val: boolean) => toggleModSelection(mod.projectId, val)"
								/>
								<div class="flex flex-col">
									<span class="text-sm font-semibold text-contrast">{{ mod.name }}</span>
									<span class="text-xs text-secondary">{{ mod.role }}</span>
								</div>
							</div>
							<span
								v-if="installedIds.has(mod.projectId)"
								class="rounded-full bg-highlight-green px-2.5 py-0.5 text-xs font-semibold text-green"
							>
								{{ formatMessage(messages.installedBadge) }}
							</span>
						</label>
					</div>

					<div class="flex justify-end pt-1">
						<Button
							type="colored"
							color="brand"
							:disabled="installingMods || selectedModIds.size === 0"
							@click="installSelectedMods"
						>
							<SpinnerIcon v-if="installingMods" class="motion-safe:animate-spin" />
							<DownloadIcon v-else />
							{{ formatMessage(messages.installModsButton, { count: selectedModIds.size }) }}
						</Button>
					</div>
				</template>
			</section>
		</div>
	</NewModal>
</template>
