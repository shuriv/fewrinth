<script setup lang="ts">
import {
	ArrowLeftRightIcon,
	DownloadIcon,
	PlusIcon,
	SearchIcon,
	SquarePlusIcon,
	UploadIcon,
} from '@modrinth/assets'
import { Button, defineMessages, Input, useVIntl } from '@modrinth/ui'
import { computed, inject, ref } from 'vue'

import FilterMenu from '@/components/ui/library/library-toolbar/filter-menu.vue'
import NewGroupModal from '@/components/ui/library/library-toolbar/new-group-modal.vue'
import SortMenu from '@/components/ui/library/library-toolbar/sort-menu.vue'
import { useLibrary } from '@/components/ui/library/use-library'
import PackImportModal from '@/features/fewrinth-packs/pack-import-modal.vue'
import BulkUpdateInstancesModal from '@/features/instances/tools/bulk-update-instances-modal.vue'
import CompareInstancesModal from '@/features/instances/tools/compare-instances-modal.vue'

const { search, selectedLibraryInstances, openNewGroupModal } = useLibrary()
const showCreationModal = inject<() => void>('showCreationModal')
const { formatMessage } = useVIntl()

const packImportModal = ref<InstanceType<typeof PackImportModal> | null>(null)
const compareModal = ref<InstanceType<typeof CompareInstancesModal> | null>(null)
const bulkUpdateModal = ref<InstanceType<typeof BulkUpdateInstancesModal> | null>(null)

const messages = defineMessages({
	search: { id: 'app.library.search.placeholder', defaultMessage: 'Search' },
	newGroup: { id: 'app.library.group.new', defaultMessage: 'New group' },
	newInstance: { id: 'app.library.instance.new', defaultMessage: 'New instance' },
	importPack: { id: 'app.library.tools.import-pack', defaultMessage: 'Import pack' },
	compareInstances: { id: 'app.library.tools.compare', defaultMessage: 'Compare' },
	updateAllMods: { id: 'app.library.tools.update-all', defaultMessage: 'Update all' },
})
const selectedInstanceIds = computed(
	() =>
		new Set([...selectedLibraryInstances.value.values()].map((selection) => selection.instanceId)),
)

function openNewGroup() {
	openNewGroupModal(selectedInstanceIds.value)
}

function openCompare() {
	const firstSelected = [...selectedInstanceIds.value][0]
	void compareModal.value?.show(firstSelected)
}
</script>

<template>
	<div class="flex flex-col gap-2">
		<div class="flex flex-wrap gap-2">
			<Input
				v-model="search"
				:icon="SearchIcon"
				type="text"
				:placeholder="formatMessage(messages.search)"
				clearable
				wrapper-class="min-w-[16rem] flex-1"
			/>
			<Button @click="openNewGroup">
				<SquarePlusIcon />
				{{ formatMessage(messages.newGroup) }}
			</Button>
			<Button type="colored" color="brand" @click="showCreationModal?.()">
				<PlusIcon />
				{{ formatMessage(messages.newInstance) }}
			</Button>
		</div>
		<div class="flex flex-wrap items-center gap-2">
			<SortMenu />
			<div class="mx-1 h-6 w-px bg-surface-5" />
			<FilterMenu />
			<div class="ml-auto flex flex-wrap items-center gap-1.5">
				<Button size="sm" type="quiet" @click="packImportModal?.showImport()">
					<UploadIcon aria-hidden="true" />
					{{ formatMessage(messages.importPack) }}
				</Button>
				<Button size="sm" type="quiet" @click="openCompare">
					<ArrowLeftRightIcon aria-hidden="true" />
					{{ formatMessage(messages.compareInstances) }}
				</Button>
				<Button size="sm" type="quiet" @click="bulkUpdateModal?.show()">
					<DownloadIcon aria-hidden="true" />
					{{ formatMessage(messages.updateAllMods) }}
				</Button>
			</div>
		</div>
	</div>
	<NewGroupModal />
	<PackImportModal ref="packImportModal" />
	<CompareInstancesModal ref="compareModal" />
	<BulkUpdateInstancesModal ref="bulkUpdateModal" />
</template>
