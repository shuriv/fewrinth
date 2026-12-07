import { provideAppBackup } from '@modrinth/ui'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { create_snapshot } from '@/helpers/snapshots'
import type { GameInstance } from '@/helpers/types'

export function provideInstanceBackup(instance: MaybeRefOrGetter<GameInstance>) {
	provideAppBackup({
		available: () => !toValue(instance)?.quarantined,
		async createBackup() {
			const source = toValue(instance)
			await create_snapshot(source.id, `${source.name} backup`)
		},
	})
}
