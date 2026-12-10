<script setup lang="ts">
import {
	LogInIcon,
	PlusIcon,
	RadioButtonCheckedIcon,
	RadioButtonIcon,
	SpinnerIcon,
	TrashIcon,
	UserIcon,
} from '@modrinth/assets'
import { Avatar, Button, defineMessages, FloatingMenu, IconButton, useVIntl } from '@modrinth/ui'
import { computed } from 'vue'

import type { MinecraftAccountsState, MinecraftCredential } from './context'

const props = defineProps<{
	accountState: MinecraftAccountsState | null
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	playingAs: {
		id: 'app.sidebar.playing-as',
		defaultMessage: 'Playing as',
	},
	notSignedIn: {
		id: 'minecraft-account.not-signed-in',
		defaultMessage: 'Not signed in',
	},
	addAccount: {
		id: 'minecraft-account.add-account',
		defaultMessage: 'Add account',
	},
	removeAccount: {
		id: 'minecraft-account.remove-account',
		defaultMessage: 'Remove account',
	},
	selectAccount: {
		id: 'minecraft-account.select-account',
		defaultMessage: 'Select account',
	},
	signInToMinecraft: {
		id: 'minecraft-account.sign-in',
		defaultMessage: 'Sign in to Minecraft',
	},
})

const tooltipText = computed(() => {
	const account = props.accountState?.selectedAccount
	if (account) {
		return `${formatMessage(messages.playingAs)}: ${account.profile.name}`
	}
	return formatMessage(messages.signInToMinecraft)
})

async function handleSelectAccount(account: MinecraftCredential, hide: () => void) {
	await props.accountState?.setAccount(account)
	hide()
}

function handleLogin(hide: () => void) {
	hide()
	void props.accountState?.login()
}
</script>

<template>
	<FloatingMenu
		v-if="accountState"
		placement="right-end"
		:distance="8"
		panel-class="!p-0 !rounded-2xl !border !border-solid !border-surface-5 !bg-surface-3 !shadow-xl"
	>
		<IconButton
			v-tooltip.right="tooltipText"
			type="quiet"
			size="xl"
			:label="tooltipText"
			class="relative brightness-100 hover:!brightness-100 focus-visible:!brightness-100"
		>
			<template v-if="accountState.selectedAccount">
				<Avatar
					:src="accountState.avatarUrl"
					alt=""
					size="32px"
					no-shadow
					class="pointer-events-none !size-8 !rounded-lg border border-solid border-surface-5"
				/>
				<span
					class="pointer-events-none absolute right-2 bottom-2 size-2 rounded-full bg-brand ring-2 ring-bg-raised"
					aria-hidden="true"
				/>
			</template>
			<UserIcon v-else class="text-secondary" />
		</IconButton>

		<template #popper="{ hide }">
			<div class="flex w-72 flex-col gap-2 p-3">
				<div class="flex items-center justify-between gap-2 px-1">
					<span class="text-xs font-semibold uppercase tracking-wide text-secondary">
						{{ formatMessage(messages.playingAs) }}
					</span>
					<span
						v-if="accountState.selectedAccount"
						class="rounded-full bg-surface-4 px-2 py-0.5 text-[11px] font-medium text-secondary"
					>
						{{ accountState.selectedAccountLabel }}
					</span>
				</div>

				<div
					v-if="accountState.accounts.length === 0"
					class="flex flex-col gap-2.5 rounded-xl border border-solid border-surface-5 bg-surface-2 p-3"
				>
					<span class="text-sm text-primary">{{ formatMessage(messages.notSignedIn) }}</span>
					<Button
						type="colored"
						color="brand"
						size="sm"
						class="w-full"
						:disabled="accountState.loginDisabled"
						@click="handleLogin(hide)"
					>
						<LogInIcon v-if="!accountState.loginDisabled" />
						<SpinnerIcon v-else class="animate-spin" />
						{{ formatMessage(messages.signInToMinecraft) }}
					</Button>
				</div>

				<template v-else>
					<div class="flex max-h-60 flex-col gap-1 overflow-y-auto">
						<div
							v-for="account in accountState.accounts"
							:key="account.profile.id"
							class="flex items-center gap-1 rounded-xl px-1 transition-colors hover:bg-surface-4/60"
						>
							<button
								type="button"
								class="flex min-w-0 flex-1 cursor-pointer items-center gap-2 border-0 bg-transparent p-1.5 text-left"
								@click="handleSelectAccount(account, hide)"
							>
								<RadioButtonCheckedIcon
									v-if="accountState.selectedAccount?.profile.id === account.profile.id"
									class="size-4 shrink-0 text-brand"
								/>
								<RadioButtonIcon v-else class="size-4 shrink-0 text-secondary" />
								<Avatar :src="accountState.getAccountAvatarUrl(account)" size="24px" />
								<span
									class="min-w-0 truncate text-sm"
									:class="
										accountState.selectedAccount?.profile.id === account.profile.id
											? 'font-semibold text-contrast'
											: 'text-primary'
									"
								>
									{{ account.profile.name }}
								</span>
							</button>
							<IconButton
								v-tooltip="formatMessage(messages.removeAccount)"
								type="quiet"
								color="red"
								size="xs"
								:label="formatMessage(messages.removeAccount)"
								@click.stop="accountState.logout(account.profile.id)"
							>
								<TrashIcon />
							</IconButton>
						</div>
					</div>

					<Button
						type="outlined"
						size="sm"
						class="w-full"
						:disabled="accountState.loginDisabled"
						@click="handleLogin(hide)"
					>
						<PlusIcon />
						{{ formatMessage(messages.addAccount) }}
					</Button>
				</template>
			</div>
		</template>
	</FloatingMenu>
</template>
