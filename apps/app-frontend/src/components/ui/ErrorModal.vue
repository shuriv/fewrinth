<script setup>
import {
	CheckIcon,
	DropdownIcon,
	FolderOpenIcon,
	HammerIcon,
	LogInIcon,
	TextSearchIcon,
	UpdatedIcon,
	WrenchIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Button,
	ButtonLink,
	Collapsible,
	defineMessages,
	injectNotificationManager,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref } from 'vue'

import { ChatIcon } from '@/assets/icons'
import ModalWrapper from '@/components/ui/modal/ModalWrapper.vue'
import { handleSevereError } from '@/composables/use-error.js'
import { injectMinecraftAccounts } from '@/features/minecraft-accounts/context'
import { install_existing_instance } from '@/helpers/install'
import { cancel_directory_change } from '@/helpers/settings.ts'
import { showAppDbBackupsFolder } from '@/helpers/utils.js'
import { openExternalUrl } from '@/platform/external-links'
import { useCopyAsPaste } from '@/shared/composables/use-copy-as-paste'

const { handleError } = injectNotificationManager()
const copyAsPaste = useCopyAsPaste()
const { formatMessage } = useVIntl()

const messages = defineMessages({
	inspectDebugInfo: {
		id: 'app.error.inspect-debug-info',
		defaultMessage: 'Inspect debug info',
	},
	copiedDebugInfo: {
		id: 'app.error.copied-debug-info',
		defaultMessage: 'Copied',
	},
	openBackupsFolder: {
		id: 'app.error.state-init.open-backups-folder',
		defaultMessage: 'Open backups folder',
	},
	titleDefault: { id: 'app.error-modal.title.default', defaultMessage: 'An error occurred' },
	titleMinecraftAuth: {
		id: 'app.error-modal.title.minecraft-auth',
		defaultMessage: 'Unable to sign in to Minecraft',
	},
	titleMinecraftSignIn: {
		id: 'app.error-modal.title.minecraft-sign-in',
		defaultMessage: 'Sign in to Minecraft',
	},
	titleDirectoryMove: {
		id: 'app.error-modal.title.directory-move',
		defaultMessage: 'Could not change app directory',
	},
	titleNoLoader: {
		id: 'app.error-modal.title.no-loader',
		defaultMessage: 'No loader selected',
	},
	titleStateInit: {
		id: 'app.error-modal.title.state-init',
		defaultMessage: 'Error initializing Fewrinth',
	},
	noErrorMessage: { id: 'app.error-modal.no-message', defaultMessage: 'No error message.' },
	networkIssuesHeading: {
		id: 'app.error-modal.network-issues.heading',
		defaultMessage: 'Network issues',
	},
	networkIssuesBody: {
		id: 'app.error-modal.network-issues.body',
		defaultMessage:
			"It looks like Fewrinth had trouble connecting to Microsoft's servers. Check your connection and try again, or sign in with an offline or Ely.by account.",
	},
	hostsFileBody: {
		id: 'app.error-modal.hosts-file.body',
		defaultMessage:
			'Fewrinth tried to connect to Microsoft / Xbox / Minecraft services, but the remote server rejected the connection. Check your hosts file, VPN, or firewall, or use an offline / Ely.by account.',
	},
	tryAnotherAccountHeading: {
		id: 'app.error-modal.try-another.heading',
		defaultMessage: 'Try another Microsoft account',
	},
	tryAnotherAccountBody: {
		id: 'app.error-modal.try-another.body',
		defaultMessage:
			"Double-check you've signed in with the right account. You may own Minecraft on a different Microsoft account, or you can use Ely.by / an offline account.",
	},
	tryAnotherAccountButton: {
		id: 'app.error-modal.try-another.button',
		defaultMessage: 'Try another account',
	},
	gamePassHeading: {
		id: 'app.error-modal.gamepass.heading',
		defaultMessage: 'Using PC Game Pass, coming from Bedrock, or just bought the game?',
	},
	gamePassBody: {
		id: 'app.error-modal.gamepass.body',
		defaultMessage:
			'Try signing in with the official Minecraft Launcher once, then come back here and sign in again. You can also play using an Ely.by or offline account.',
	},
	trySignInAgainButton: {
		id: 'app.error-modal.try-sign-in-again',
		defaultMessage: 'Try signing in again',
	},
	signInToMinecraftButton: {
		id: 'app.error-modal.sign-in-minecraft',
		defaultMessage: 'Sign in to Minecraft',
	},
	dirPermissionsHeading: {
		id: 'app.error-modal.dir-permissions.heading',
		defaultMessage: 'Change directory permissions',
	},
	dirPermissionsBody: {
		id: 'app.error-modal.dir-permissions.body',
		defaultMessage:
			'It looks like Fewrinth is unable to write to the directory you selected. Adjust directory permissions and try again, or cancel the directory change.',
	},
	notEnoughSpaceHeading: {
		id: 'app.error-modal.no-space.heading',
		defaultMessage: 'Not enough space',
	},
	notEnoughSpaceBody: {
		id: 'app.error-modal.no-space.body',
		defaultMessage:
			'There is not enough free space on the disk containing the selected directory. Free up some space and try again, or cancel the directory change.',
	},
	dirMoveGenericBody: {
		id: 'app.error-modal.dir-move.body',
		defaultMessage:
			'Fewrinth is unable to migrate to the new directory you selected. Contact support for help or cancel the directory change.',
	},
	retryDirChangeButton: {
		id: 'app.error-modal.dir-move.retry',
		defaultMessage: 'Retry directory change',
	},
	cancelDirChangeButton: {
		id: 'app.error-modal.dir-move.cancel',
		defaultMessage: 'Cancel directory change',
	},
	signInRequiredBody: {
		id: 'app.error-modal.sign-in-required.body',
		defaultMessage:
			'To play this instance, you must sign in. You can use a Microsoft account, an Ely.by account, or an offline profile.',
	},
	stateInitBody: {
		id: 'app.error-modal.state-init.body',
		defaultMessage:
			'Fewrinth failed to load correctly. This may be caused by a corrupted file or missing application files.',
	},
	stateInitStepsIntro: {
		id: 'app.error-modal.state-init.steps-intro',
		defaultMessage: 'Try fixing it in one of the following ways:',
	},
	stateInitStep1: {
		id: 'app.error-modal.state-init.step-1',
		defaultMessage: 'Make sure you are connected to the internet, then restart the app.',
	},
	stateInitStep2: {
		id: 'app.error-modal.state-init.step-2',
		defaultMessage: 'Redownload and reinstall the app.',
	},
	noLoaderBody1: {
		id: 'app.error-modal.no-loader.body-1',
		defaultMessage: 'Fewrinth could not find the loader version for this instance.',
	},
	noLoaderBody2: {
		id: 'app.error-modal.no-loader.body-2',
		defaultMessage: 'To resolve this, repair the instance using the button below.',
	},
	repairInstanceButton: {
		id: 'app.error-modal.no-loader.repair',
		defaultMessage: 'Repair instance',
	},
	supportHint: {
		id: 'app.error-modal.support-hint',
		defaultMessage:
			'If nothing helps, open an issue on GitHub Issues and attach the debug information below:',
	},
	getSupportButton: { id: 'app.error-modal.get-support', defaultMessage: 'Get support' },
	closeButton: { id: 'app.error-modal.close', defaultMessage: 'Close' },
	debugInformationHeading: {
		id: 'app.error-modal.debug-info.heading',
		defaultMessage: 'Debug information',
	},
})

const errorModal = ref()
const error = ref()
const closable = ref(true)
const errorCollapsed = ref(false)

const title = ref(formatMessage(messages.titleDefault))
const errorType = ref('unknown')
const supportLink = ref('https://github.com/shuriv/fewrinth/issues')
const metadata = ref({})
const minecraftAccounts = injectMinecraftAccounts()

defineExpose({
	async show(errorVal, context, canClose = true, source = null) {
		console.log(errorVal, context, canClose, source)
		closable.value = canClose

		if (errorVal.code?.startsWith('minecraft_auth_')) {
			title.value = formatMessage(messages.titleMinecraftAuth)
			errorType.value = 'minecraft_auth'
			supportLink.value = 'https://github.com/shuriv/fewrinth/issues'

			if (errorVal.code === 'minecraft_auth_network') {
				metadata.value.network = true
			}
			if (errorVal.code === 'minecraft_auth_connection_refused') {
				metadata.value.hostsFile = true
			}
		} else if (errorVal.message && errorVal.message.includes('User is not logged in')) {
			title.value = formatMessage(messages.titleMinecraftSignIn)
			errorType.value = 'minecraft_sign_in'
			supportLink.value = 'https://github.com/shuriv/fewrinth/issues'
		} else if (errorVal.code?.startsWith('directory_move_')) {
			title.value = formatMessage(messages.titleDirectoryMove)
			errorType.value = 'directory_move'
			supportLink.value = 'https://github.com/shuriv/fewrinth/issues'

			if (errorVal.code === 'directory_move_permission_denied') {
				metadata.value.readOnly = true
			}

			if (errorVal.code === 'directory_move_no_space') {
				metadata.value.notEnoughSpace = true
			}
		} else if (errorVal.code === 'no_loader_version') {
			title.value = formatMessage(messages.titleNoLoader)
			errorType.value = 'no_loader_version'
			supportLink.value = 'https://github.com/shuriv/fewrinth/issues'
			metadata.value.instanceId = context.instanceId
		} else if (source === 'state_init') {
			title.value = formatMessage(messages.titleStateInit)
			errorType.value = 'state_init'
			supportLink.value = 'https://github.com/shuriv/fewrinth/issues'
		} else {
			title.value = formatMessage(messages.titleDefault)
			errorType.value = 'unknown'
			supportLink.value = 'https://github.com/shuriv/fewrinth/issues'
			metadata.value = {}
		}

		error.value = errorVal
		errorModal.value.show()
	},
})

const loadingMinecraft = ref(false)
async function loginMinecraft() {
	try {
		loadingMinecraft.value = true
		errorModal.value.hide()
		await minecraftAccounts.value?.login()
	} catch (err) {
		handleSevereError(err)
	} finally {
		loadingMinecraft.value = false
	}
}

async function cancelDirectoryChange() {
	try {
		await cancel_directory_change()
		window.location.reload()
	} catch (err) {
		handleError(err)
	}
}

function retryDirectoryChange() {
	window.location.reload()
}

async function openDbBackupsFolder() {
	await showAppDbBackupsFolder().catch(handleError)
}

const loadingRepair = ref(false)
async function repairInstance() {
	loadingRepair.value = true
	try {
		await install_existing_instance(metadata.value.instanceId, false)
		errorModal.value.hide()
	} catch (err) {
		handleSevereError(err)
	}
	loadingRepair.value = false
}

const hasDebugInfo = computed(
	() =>
		errorType.value === 'directory_move' ||
		errorType.value === 'minecraft_auth' ||
		errorType.value === 'state_init' ||
		errorType.value === 'no_loader_version',
)

const debugInfo = computed(
	() => error.value?.message ?? error.value ?? formatMessage(messages.noErrorMessage),
)

const copied = ref(false)
const copying = ref(false)

async function inspectDebugInfo(text) {
	copying.value = true
	try {
		const url = await copyAsPaste(text)
		if (url) await openExternalUrl(url)
	} finally {
		copying.value = false
	}
	copied.value = true
	setTimeout(() => {
		copied.value = false
	}, 3000)
}
</script>

<template>
	<ModalWrapper ref="errorModal" :header="title" :closable="closable">
		<div class="modal-body max-w-[550px]">
			<div class="markdown-body">
				<template v-if="errorType === 'minecraft_auth'">
					<template v-if="metadata.network">
						<h3>{{ formatMessage(messages.networkIssuesHeading) }}</h3>
						<p>{{ formatMessage(messages.networkIssuesBody) }}</p>
						<div class="cta-button">
							<button class="btn btn-primary" :disabled="loadingMinecraft" @click="loginMinecraft">
								<LogInIcon /> {{ formatMessage(messages.signInToMinecraftButton) }}
							</button>
						</div>
					</template>
					<template v-else-if="metadata.hostsFile">
						<h3>{{ formatMessage(messages.networkIssuesHeading) }}</h3>
						<p>{{ formatMessage(messages.hostsFileBody) }}</p>
						<div class="cta-button">
							<button class="btn btn-primary" :disabled="loadingMinecraft" @click="loginMinecraft">
								<LogInIcon /> {{ formatMessage(messages.signInToMinecraftButton) }}
							</button>
						</div>
					</template>
					<template v-else>
						<h3>{{ formatMessage(messages.tryAnotherAccountHeading) }}</h3>
						<p>{{ formatMessage(messages.tryAnotherAccountBody) }}</p>
						<div class="cta-button">
							<button class="btn btn-primary" :disabled="loadingMinecraft" @click="loginMinecraft">
								<LogInIcon /> {{ formatMessage(messages.tryAnotherAccountButton) }}
							</button>
						</div>
						<h3>{{ formatMessage(messages.gamePassHeading) }}</h3>
						<p>{{ formatMessage(messages.gamePassBody) }}</p>
					</template>
					<div class="cta-button">
						<button class="btn btn-primary" :disabled="loadingMinecraft" @click="loginMinecraft">
							<LogInIcon /> {{ formatMessage(messages.trySignInAgainButton) }}
						</button>
					</div>
				</template>
				<template v-if="errorType === 'directory_move'">
					<template v-if="metadata.readOnly">
						<h3>{{ formatMessage(messages.dirPermissionsHeading) }}</h3>
						<p>{{ formatMessage(messages.dirPermissionsBody) }}</p>
					</template>
					<template v-else-if="metadata.notEnoughSpace">
						<h3>{{ formatMessage(messages.notEnoughSpaceHeading) }}</h3>
						<p>{{ formatMessage(messages.notEnoughSpaceBody) }}</p>
					</template>
					<template v-else>
						<p>{{ formatMessage(messages.dirMoveGenericBody) }}</p>
					</template>

					<div class="cta-button">
						<button class="btn" @click="retryDirectoryChange">
							<UpdatedIcon /> {{ formatMessage(messages.retryDirChangeButton) }}
						</button>
						<button class="btn btn-danger" @click="cancelDirectoryChange">
							<XIcon /> {{ formatMessage(messages.cancelDirChangeButton) }}
						</button>
					</div>
				</template>
				<div v-else-if="errorType === 'minecraft_sign_in'">
					<p>{{ formatMessage(messages.signInRequiredBody) }}</p>
					<div class="cta-button">
						<button class="btn btn-primary" :disabled="loadingMinecraft" @click="loginMinecraft">
							<LogInIcon /> {{ formatMessage(messages.signInToMinecraftButton) }}
						</button>
					</div>
				</div>
				<template v-else-if="errorType === 'state_init'">
					<p>{{ formatMessage(messages.stateInitBody) }}</p>
					<p>{{ formatMessage(messages.stateInitStepsIntro) }}</p>
					<ul>
						<li>{{ formatMessage(messages.stateInitStep1) }}</li>
						<li>{{ formatMessage(messages.stateInitStep2) }}</li>
					</ul>
				</template>
				<template v-else-if="errorType === 'no_loader_version'">
					<p>{{ formatMessage(messages.noLoaderBody1) }}</p>
					<p>{{ formatMessage(messages.noLoaderBody2) }}</p>
					<div class="cta-button">
						<button class="btn btn-primary" :disabled="loadingRepair" @click="repairInstance">
							<HammerIcon /> {{ formatMessage(messages.repairInstanceButton) }}
						</button>
					</div>
				</template>
				<template v-else>
					{{ debugInfo }}
				</template>
				<template v-if="hasDebugInfo">
					<div class="w-full h-[1px] bg-surface-5 mb-3"></div>
					<p>{{ formatMessage(messages.supportHint) }}</p>
				</template>
			</div>
			<div class="flex items-center gap-2">
				<ButtonLink :href="supportLink" @click="errorModal.hide()"
					><ChatIcon /> {{ formatMessage(messages.getSupportButton) }}</ButtonLink
				>
				<Button v-if="closable" @click="errorModal.hide()"
					><XIcon /> {{ formatMessage(messages.closeButton) }}</Button
				>
			</div>
			<template v-if="hasDebugInfo">
				<div class="flex flex-col gap-2">
					<div class="w-full h-[1px] bg-surface-5"></div>

					<div class="overflow-clip">
						<button
							class="flex items-center justify-between w-full bg-transparent border-0 py-4 cursor-pointer"
							@click="errorCollapsed = !errorCollapsed"
						>
							<span class="flex items-center gap-2 text-contrast font-extrabold m-0">
								<WrenchIcon class="h-4 w-4" />
								{{ formatMessage(messages.debugInformationHeading) }}
							</span>
							<DropdownIcon
								class="h-5 w-5 text-secondary transition-transform"
								:class="{ 'rotate-180': !errorCollapsed }"
							/>
						</button>
						<Collapsible :collapsed="errorCollapsed">
							<div class="p-3 bg-surface-2 rounded-2xl text-xs flex flex-col gap-3 max-w-full">
								<div
									class="m-0 p-0 rounded-none bg-transparent text-sm font-mono break-words overflow-auto"
								>
									{{ debugInfo }}
									<button class="btn" @click="openDbBackupsFolder">
										<FolderOpenIcon aria-hidden="true" />
										{{ formatMessage(messages.openBackupsFolder) }}
									</button>
								</div>
								<Button
									type="outlined"
									size="xs"
									class="w-fit"
									:disabled="copied || copying"
									@click="inspectDebugInfo(debugInfo)"
								>
									<CheckIcon v-if="copied" />
									<TextSearchIcon v-else />
									{{ formatMessage(copied ? messages.copiedDebugInfo : messages.inspectDebugInfo) }}
								</Button>
							</div>
						</Collapsible>
					</div>
				</div>
			</template>
		</div>
	</ModalWrapper>
</template>

<style>
.light-mode {
	--color-orange-bg: rgba(255, 163, 71, 0.2);
}

.dark-mode,
.oled-mode {
	--color-orange-bg: rgba(224, 131, 37, 0.2);
}
</style>

<style scoped lang="scss">
.cta-button {
	display: flex;
	align-items: center;
	justify-content: center;
	padding: 0.5rem;
	gap: 0.5rem;
}

.warning-banner {
	display: flex;
	flex-direction: column;
	gap: 0.5rem;
	padding: var(--gap-lg);
	background-color: var(--color-orange-bg);
	border: 2px solid var(--color-orange);
	border-radius: var(--radius-md);
	margin-bottom: 1rem;
}

.warning-banner__title {
	display: flex;
	align-items: center;
	gap: 0.5rem;
	font-weight: 700;

	svg {
		color: var(--color-orange);
		height: 1.5rem;
		width: 1.5rem;
	}
}

.modal-body {
	display: flex;
	flex-direction: column;
	gap: var(--gap-md);
}

.markdown-body {
	overflow: auto;
}
</style>
