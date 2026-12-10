<script setup lang="ts">
import { ArrowLeftRightIcon, CheckIcon, SpinnerIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	Checkbox,
	defineMessages,
	injectNotificationManager,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { ref } from 'vue'

import { instanceKeys } from '@/pages/instance/query-options'
import {
	type CurseForgeMigrationCandidate,
	findCurseForgeMigrations,
	migrateCurseForgeToModrinth,
} from '@/platform/app-lib/fewrinth/commands'

const emit = defineEmits<{
	migrated: []
}>()

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const queryClient = useQueryClient()

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const instanceId = ref('')
const loading = ref(false)
const migrating = ref(false)
const candidates = ref<CurseForgeMigrationCandidate[]>([])
const selectedPaths = ref<Set<string>>(new Set())
const migratedPaths = ref<Set<string>>(new Set())

async function show(id: string) {
	instanceId.value = id
	candidates.value = []
	selectedPaths.value = new Set()
	migratedPaths.value = new Set()
	loading.value = true
	modal.value?.show()

	try {
		const found = await findCurseForgeMigrations(id)
		candidates.value = found
		selectedPaths.value = new Set(
			found.filter((c) => c.confidence === 'high').map((c) => c.filePath),
		)
	} catch (error) {
		handleError(error as Error)
	} finally {
		loading.value = false
	}
}

function togglePath(path: string, checked: boolean) {
	const next = new Set(selectedPaths.value)
	if (checked) next.add(path)
	else next.delete(path)
	selectedPaths.value = next
}

async function runMigration() {
	if (migrating.value || selectedPaths.value.size === 0) return
	migrating.value = true
	let done = 0
	try {
		for (const item of candidates.value) {
			if (!selectedPaths.value.has(item.filePath) || migratedPaths.value.has(item.filePath)) {
				continue
			}
			await migrateCurseForgeToModrinth(instanceId.value, item.filePath, item.modrinthVersionId)
			const next = new Set(migratedPaths.value)
			next.add(item.filePath)
			migratedPaths.value = next
			done++
		}
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		emit('migrated')
		addNotification({
			type: 'success',
			title: formatMessage(messages.doneTitle),
			text: formatMessage(messages.doneText, { count: done }),
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		migrating.value = false
	}
}

defineExpose({ show })

const messages = defineMessages({
	header: {
		id: 'app.cf-migrate.header',
		defaultMessage: 'Migrate CurseForge mods to Modrinth',
	},
	scanning: {
		id: 'app.cf-migrate.scanning',
		defaultMessage: 'Searching Modrinth for compatible matches...',
	},
	empty: {
		id: 'app.cf-migrate.empty',
		defaultMessage: 'No matching Modrinth versions were found for your CurseForge mods.',
	},
	highMatch: { id: 'app.cf-migrate.high', defaultMessage: 'Exact match' },
	mediumMatch: { id: 'app.cf-migrate.medium', defaultMessage: 'Similar match' },
	migratedBadge: { id: 'app.cf-migrate.migrated', defaultMessage: 'Migrated' },
	migrateButton: {
		id: 'app.cf-migrate.button',
		defaultMessage: 'Migrate {count} selected item(s)',
	},
	doneTitle: { id: 'app.cf-migrate.done.title', defaultMessage: 'Migration complete' },
	doneText: {
		id: 'app.cf-migrate.done.text',
		defaultMessage: 'Replaced {count} CurseForge file(s) with Modrinth versions.',
	},
})
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header)"
		width="680px"
		max-width="min(740px, 94vw)"
	>
		<div class="flex flex-col gap-4">
			<div v-if="loading" class="flex items-center justify-center gap-3 py-12 text-secondary">
				<SpinnerIcon class="size-5 text-brand motion-safe:animate-spin" />
				<span class="text-sm">{{ formatMessage(messages.scanning) }}</span>
			</div>

			<div
				v-else-if="candidates.length === 0"
				class="rounded-2xl border border-solid border-surface-5 bg-surface-3 p-8 text-center text-sm text-secondary"
			>
				{{ formatMessage(messages.empty) }}
			</div>

			<template v-else>
				<div class="flex max-h-[54vh] flex-col gap-2 overflow-y-auto pr-1">
					<label
						v-for="item in candidates"
						:key="item.filePath"
						class="flex cursor-pointer items-center justify-between gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-3"
					>
						<div class="flex min-w-0 items-center gap-2.5">
							<Checkbox
								:model-value="selectedPaths.has(item.filePath)"
								:disabled="migrating || migratedPaths.has(item.filePath)"
								@update:model-value="(val: boolean) => togglePath(item.filePath, val)"
							/>
							<Avatar
								:src="item.modrinthIconUrl ?? undefined"
								:alt="item.modrinthTitle"
								size="36px"
							/>
							<div class="flex min-w-0 flex-col">
								<div class="flex items-center gap-1.5 text-sm font-semibold text-contrast">
									<span class="truncate">{{ item.cfTitle }}</span>
									<ArrowLeftRightIcon class="size-3.5 shrink-0 text-secondary" />
									<span class="truncate text-[#1bd96a]">{{ item.modrinthTitle }}</span>
								</div>
								<span class="truncate text-xs text-secondary">
									{{ item.fileName }} → v{{ item.modrinthVersionNumber }}
								</span>
							</div>
						</div>
						<span
							v-if="migratedPaths.has(item.filePath)"
							class="shrink-0 rounded-full bg-highlight-green px-2.5 py-0.5 text-xs font-semibold text-green"
						>
							<CheckIcon class="inline size-3" /> {{ formatMessage(messages.migratedBadge) }}
						</span>
						<span
							v-else
							class="shrink-0 rounded-full px-2.5 py-0.5 text-[11px] font-semibold"
							:class="
								item.confidence === 'high'
									? 'bg-[#1bd96a]/15 text-[#1bd96a]'
									: 'bg-orange/15 text-orange'
							"
						>
							{{
								formatMessage(
									item.confidence === 'high' ? messages.highMatch : messages.mediumMatch,
								)
							}}
						</span>
					</label>
				</div>

				<div class="flex justify-end">
					<Button
						type="colored"
						color="brand"
						:disabled="migrating || selectedPaths.size === 0"
						@click="runMigration"
					>
						<SpinnerIcon v-if="migrating" class="motion-safe:animate-spin" />
						<ArrowLeftRightIcon v-else />
						{{ formatMessage(messages.migrateButton, { count: selectedPaths.size }) }}
					</Button>
				</div>
			</template>
		</div>
	</NewModal>
</template>
