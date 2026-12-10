<script setup lang="ts">
import { DatabaseIcon, LoaderCircleIcon, SparklesIcon, TrashIcon } from '@modrinth/assets'
import {
	Button,
	defineMessages,
	injectNotificationManager,
	useFormatBytes,
	useVIntl,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import {
	getCasUsageSummary,
	getCurseForgeApiKeyStatus,
	indexAllInstancesIntoCas,
	runCasGc,
	setCurseForgeApiKey,
} from '@/platform/app-lib/fewrinth/commands'

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const formatBytes = useFormatBytes()
const queryClient = useQueryClient()

const casQueryKey = ['fewrinth', 'cas-usage'] as const

const { data: casUsage, isPending: loading } = useQuery({
	queryKey: casQueryKey,
	networkMode: 'always',
	queryFn: () => getCasUsageSummary(),
})

const indexMutation = useMutation({
	networkMode: 'always',
	mutationFn: () => indexAllInstancesIntoCas(),
	onSuccess: (report) => {
		queryClient.setQueryData(casQueryKey, report.summary)
		addNotification({
			type: 'success',
			title: formatMessage(messages.indexSuccessTitle),
			text: formatMessage(messages.indexSuccessText, {
				instances: report.instancesIndexed,
				linked: report.hardLinked,
			}),
		})
	},
	onError: handleError,
})

const gcMutation = useMutation({
	networkMode: 'always',
	mutationFn: () => runCasGc(0),
	onSuccess: (report) => {
		void queryClient.invalidateQueries({ queryKey: casQueryKey })
		const totalFreed = report.freedBytes + report.tmpFreedBytes
		addNotification({
			type: 'success',
			title: formatMessage(messages.gcSuccessTitle),
			text:
				totalFreed > 0
					? formatMessage(messages.gcSuccessFreed, {
							count: report.removed,
							size: formatBytes(totalFreed, 1),
						})
					: formatMessage(messages.gcNothing),
		})
	},
	onError: handleError,
})

const busy = computed(
	() => loading.value || indexMutation.isPending.value || gcMutation.isPending.value,
)

const cfKeyQueryKey = ['fewrinth', 'curseforge-api-key'] as const
const cfApiKeyInput = ref('')
const { data: cfKeyConfigured } = useQuery({
	queryKey: cfKeyQueryKey,
	networkMode: 'always',
	queryFn: () => getCurseForgeApiKeyStatus(),
})

const saveCfKeyMutation = useMutation({
	networkMode: 'always',
	mutationFn: (key: string | null) => setCurseForgeApiKey(key),
	onSuccess: (configured) => {
		queryClient.setQueryData(cfKeyQueryKey, configured)
		cfApiKeyInput.value = ''
		addNotification({
			type: 'success',
			title: formatMessage(messages.cfKeySavedTitle),
			text: formatMessage(configured ? messages.cfKeySavedCustom : messages.cfKeySavedDefault),
		})
	},
	onError: handleError,
})

const messages = defineMessages({
	title: {
		id: 'app.settings.cas.title',
		defaultMessage: 'Fewrinth CAS deduplication',
	},
	description: {
		id: 'app.settings.cas.description',
		defaultMessage:
			'Store shared mods, resource packs, and shaders once and hard-link them across instances using fewrinth.json manifests.',
	},
	storedObjects: {
		id: 'app.settings.cas.stored-objects',
		defaultMessage: 'Stored objects',
	},
	savedSpace: {
		id: 'app.settings.cas.saved-space',
		defaultMessage: 'Saved by deduplication',
	},
	unreferenced: {
		id: 'app.settings.cas.unreferenced',
		defaultMessage: 'Unused in CAS',
	},
	objectsCount: {
		id: 'app.settings.cas.objects-count',
		defaultMessage: '{count, number} objects',
	},
	linksAcross: {
		id: 'app.settings.cas.links-across',
		defaultMessage: '{links, number} links · {instances, number} instances',
	},
	optimizeButton: {
		id: 'app.settings.cas.optimize',
		defaultMessage: 'Deduplicate instances',
	},
	optimizingButton: {
		id: 'app.settings.cas.optimizing',
		defaultMessage: 'Indexing...',
	},
	gcButton: {
		id: 'app.settings.cas.gc',
		defaultMessage: 'Run CAS GC',
	},
	gcRunningButton: {
		id: 'app.settings.cas.gc-running',
		defaultMessage: 'Cleaning...',
	},
	indexSuccessTitle: {
		id: 'app.settings.cas.index-success.title',
		defaultMessage: 'Instances indexed into CAS',
	},
	indexSuccessText: {
		id: 'app.settings.cas.index-success.text',
		defaultMessage: 'Indexed {instances} instance(s) and hard-linked {linked} asset(s).',
	},
	gcSuccessTitle: {
		id: 'app.settings.cas.gc-success.title',
		defaultMessage: 'CAS garbage collection finished',
	},
	gcSuccessFreed: {
		id: 'app.settings.cas.gc-success.freed',
		defaultMessage: 'Removed {count} unused object(s) and freed {size}.',
	},
	gcNothing: {
		id: 'app.settings.cas.gc-success.nothing',
		defaultMessage: 'No unused CAS objects to remove.',
	},
	cfTitle: {
		id: 'app.settings.curseforge.title',
		defaultMessage: 'CurseForge integration',
	},
	cfDescription: {
		id: 'app.settings.curseforge.description',
		defaultMessage:
			'CurseForge browsing and downloads work out of the box via the public proxy. You can optionally enter your own CurseForge Core API key to talk directly to api.curseforge.com.',
	},
	cfKeyPlaceholder: {
		id: 'app.settings.curseforge.placeholder',
		defaultMessage: 'Optional CurseForge API key ($2a$10$...)',
	},
	cfKeyStatusCustom: {
		id: 'app.settings.curseforge.status.custom',
		defaultMessage: 'Using custom CurseForge API key',
	},
	cfKeyStatusDefault: {
		id: 'app.settings.curseforge.status.default',
		defaultMessage: 'Using built-in CurseForge proxy (no key required)',
	},
	cfKeySave: {
		id: 'app.settings.curseforge.save',
		defaultMessage: 'Save key',
	},
	cfKeyClear: {
		id: 'app.settings.curseforge.clear',
		defaultMessage: 'Reset to default',
	},
	cfKeySavedTitle: {
		id: 'app.settings.curseforge.saved.title',
		defaultMessage: 'CurseForge API updated',
	},
	cfKeySavedCustom: {
		id: 'app.settings.curseforge.saved.custom',
		defaultMessage: 'Fewrinth will now use your custom CurseForge API key.',
	},
	cfKeySavedDefault: {
		id: 'app.settings.curseforge.saved.default',
		defaultMessage: 'Reverted to the built-in CurseForge proxy.',
	},
})
</script>

<template>
	<section class="flex flex-col gap-4" aria-labelledby="fewrinth-cas-title">
		<div class="flex flex-col gap-1">
			<div class="flex items-center gap-2">
				<DatabaseIcon class="size-5 text-brand" aria-hidden="true" />
				<h2 id="fewrinth-cas-title" class="m-0 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.title) }}
				</h2>
			</div>
			<p class="m-0 text-secondary">
				{{ formatMessage(messages.description) }}
			</p>
		</div>

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
			<div
				class="flex flex-col gap-1 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
			>
				<span class="text-xs font-medium text-secondary">
					{{ formatMessage(messages.storedObjects) }}
				</span>
				<span class="text-xl font-bold text-contrast tabular-nums">
					{{ casUsage ? formatBytes(casUsage.totalBytes, 1) : '—' }}
				</span>
				<span class="text-xs text-secondary tabular-nums">
					{{ casUsage ? formatMessage(messages.objectsCount, { count: casUsage.objects }) : '' }}
				</span>
			</div>

			<div
				class="flex flex-col gap-1 rounded-2xl border border-solid border-brand/30 bg-brand-highlight p-4"
			>
				<span class="text-xs font-medium text-brand">
					{{ formatMessage(messages.savedSpace) }}
				</span>
				<span class="text-xl font-bold text-contrast tabular-nums">
					{{ casUsage ? formatBytes(casUsage.dedupSavedBytes, 1) : '—' }}
				</span>
				<span class="text-xs text-secondary tabular-nums">
					{{
						casUsage
							? formatMessage(messages.linksAcross, {
									links: casUsage.totalLinks,
									instances: casUsage.manifestInstances,
								})
							: ''
					}}
				</span>
			</div>

			<div
				class="flex flex-col gap-1 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
			>
				<span class="text-xs font-medium text-secondary">
					{{ formatMessage(messages.unreferenced) }}
				</span>
				<span class="text-xl font-bold text-contrast tabular-nums">
					{{ casUsage ? formatBytes(casUsage.unreferencedBytes, 1) : '—' }}
				</span>
				<span class="text-xs text-secondary tabular-nums">
					{{
						casUsage
							? formatMessage(messages.objectsCount, { count: casUsage.unreferencedObjects })
							: ''
					}}
				</span>
			</div>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<Button type="colored" color="brand" :disabled="busy" @click="indexMutation.mutate()">
				<LoaderCircleIcon
					v-if="indexMutation.isPending.value"
					class="motion-safe:animate-spin"
					aria-hidden="true"
				/>
				<SparklesIcon v-else aria-hidden="true" />
				{{
					formatMessage(
						indexMutation.isPending.value ? messages.optimizingButton : messages.optimizeButton,
					)
				}}
			</Button>

			<Button
				type="outlined"
				color="red"
				:disabled="busy || !casUsage || casUsage.unreferencedObjects === 0"
				@click="gcMutation.mutate()"
			>
				<LoaderCircleIcon
					v-if="gcMutation.isPending.value"
					class="motion-safe:animate-spin"
					aria-hidden="true"
				/>
				<TrashIcon v-else aria-hidden="true" />
				{{
					formatMessage(gcMutation.isPending.value ? messages.gcRunningButton : messages.gcButton)
				}}
			</Button>
		</div>

		<div
			class="flex flex-col gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
		>
			<div class="flex flex-wrap items-center justify-between gap-2">
				<span class="text-sm font-semibold text-contrast">
					{{ formatMessage(messages.cfTitle) }}
				</span>
				<span
					class="rounded-full px-2.5 py-0.5 text-xs font-medium"
					:class="
						cfKeyConfigured ? 'bg-[#f16436]/15 text-[#f16436]' : 'bg-surface-4 text-secondary'
					"
				>
					{{
						formatMessage(
							cfKeyConfigured ? messages.cfKeyStatusCustom : messages.cfKeyStatusDefault,
						)
					}}
				</span>
			</div>
			<p class="m-0 text-xs text-secondary">
				{{ formatMessage(messages.cfDescription) }}
			</p>
			<div class="flex flex-wrap items-center gap-2">
				<input
					v-model="cfApiKeyInput"
					type="password"
					autocomplete="off"
					spellcheck="false"
					:placeholder="formatMessage(messages.cfKeyPlaceholder)"
					class="min-w-[220px] flex-1 rounded-xl border border-solid border-surface-5 bg-surface-2 px-3 py-1.5 text-sm text-contrast outline-none focus:border-brand"
				/>
				<Button
					size="sm"
					type="colored"
					color="brand"
					:disabled="!cfApiKeyInput.trim() || saveCfKeyMutation.isPending.value"
					@click="saveCfKeyMutation.mutate(cfApiKeyInput.trim())"
				>
					{{ formatMessage(messages.cfKeySave) }}
				</Button>
				<Button
					v-if="cfKeyConfigured"
					size="sm"
					type="outlined"
					:disabled="saveCfKeyMutation.isPending.value"
					@click="saveCfKeyMutation.mutate(null)"
				>
					{{ formatMessage(messages.cfKeyClear) }}
				</Button>
			</div>
		</div>

		<hr class="m-0 w-full border-0 border-t border-solid border-surface-5" />
	</section>
</template>
