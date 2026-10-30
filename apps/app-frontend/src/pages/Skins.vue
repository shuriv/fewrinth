<script setup lang="ts">
import {
	EditIcon,
	ExternalIcon,
	LogInIcon,
	PlusIcon,
	TrashIcon,
	UpdatedIcon,
} from '@modrinth/assets'
import {
	Button,
	ButtonStyled,
	ConfirmModal,
	defineMessages,
	injectNotificationManager,
	SkinButton,
	SkinLikeTextButton,
	SkinPreviewRenderer,
	useVIntl,
} from '@modrinth/ui'
import { arrayBufferToBase64 } from '@modrinth/utils'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computedAsync } from '@vueuse/core'
import type { Ref } from 'vue'
import { computed, inject, onMounted, onUnmounted, ref, useTemplateRef, watch } from 'vue'

import type AccountsCard from '@/components/ui/AccountsCard.vue'
import LoginModal from '@/components/ui/modal/LoginModal.vue'
import EditSkinModal from '@/components/ui/skin/EditSkinModal.vue'
import SelectCapeModal from '@/components/ui/skin/SelectCapeModal.vue'
import UploadSkinModal from '@/components/ui/skin/UploadSkinModal.vue'
import { trackEvent } from '@/helpers/analytics'
import { get_default_user, users } from '@/helpers/auth'
import type { RenderResult } from '@/helpers/rendering/batch-skin-renderer.ts'
import { generateSkinPreviews, skinBlobUrlMap } from '@/helpers/rendering/batch-skin-renderer.ts'
import { get as getSettings } from '@/helpers/settings.ts'
import type { Cape, Skin, SkinTextureUrl } from '@/helpers/skins.ts'
import {
	equip_skin,
	filterDefaultSkins,
	filterSavedSkins,
	get_available_capes,
	get_available_skins,
	get_normalized_skin_texture,
	normalize_skin_texture,
	remove_custom_skin,
	set_default_cape,
} from '@/helpers/skins.ts'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	title: {
		id: 'skins.title',
		defaultMessage: 'Skins',
	},
	beta: {
		id: 'skins.beta',
		defaultMessage: 'Beta',
	},
	changeCape: {
		id: 'skins.change-cape',
		defaultMessage: 'Change cape',
	},
	changeCapeTooltip: {
		id: 'skins.change-cape.tooltip',
		defaultMessage: 'The equipped skin is overriding the default cape.',
	},
	savedSkins: {
		id: 'skins.saved-skins',
		defaultMessage: 'Saved skins',
	},
	addSkin: {
		id: 'skins.add-skin',
		defaultMessage: 'Add a skin',
	},
	editSkin: {
		id: 'skins.edit-skin',
		defaultMessage: 'Edit skin',
	},
	edit: {
		id: 'skins.edit',
		defaultMessage: 'Edit',
	},
	deleteSkin: {
		id: 'skins.delete-skin',
		defaultMessage: 'Delete skin',
	},
	defaultSkins: {
		id: 'skins.default-skins',
		defaultMessage: 'Default skins',
	},
	elybyTitle: {
		id: 'skins.elyby.title',
		defaultMessage: 'Ely.by skins and capes',
	},
	elybyDescription: {
		id: 'skins.elyby.description',
		defaultMessage:
			'Your Ely.by skin and cape are applied in-game automatically. Ely.by manages skins on its own website, so change them there.',
	},
	elybyManage: {
		id: 'skins.elyby.manage',
		defaultMessage: 'Manage on Ely.by',
	},
	signInTitle: {
		id: 'skins.sign-in.title',
		defaultMessage: 'Please sign in',
	},
	signInDescription: {
		id: 'skins.sign-in.description',
		defaultMessage:
			'Sign in to manage your Minecraft skins. Use a Microsoft, offline, or Ely.by account.',
	},
	signInButton: {
		id: 'skins.sign-in.button',
		defaultMessage: 'Sign in',
	},
	offlineTitle: {
		id: 'skins.offline.title',
		defaultMessage: 'Offline account',
	},
	offlineDescription: {
		id: 'skins.offline.description',
		defaultMessage:
			'Skins are loaded from Mojang, so they need a Microsoft or Ely.by account. Offline accounts can still play.',
	},
	offlineButton: {
		id: 'skins.offline.button',
		defaultMessage: 'Add an account',
	},
	deleteTitle: {
		id: 'skins.delete.title',
		defaultMessage: 'Are you sure you want to delete this skin?',
	},
	deleteDescription: {
		id: 'skins.delete.description',
		defaultMessage: 'This will permanently delete the selected skin. This action cannot be undone.',
	},
	deleteButton: {
		id: 'skins.delete.button',
		defaultMessage: 'Delete',
	},
	slowDownTitle: {
		id: 'skins.slow-down.title',
		defaultMessage: 'Slow down!',
	},
	slowDownSkin: {
		id: 'skins.slow-down.skin',
		defaultMessage:
			"You're changing your skin too frequently. Mojang's servers have temporarily blocked further requests. Please wait a moment before trying again.",
	},
	slowDownCape: {
		id: 'skins.slow-down.cape',
		defaultMessage:
			"You're changing your cape too frequently. Mojang's servers have temporarily blocked further requests. Please wait a moment before trying again.",
	},
})

const editSkinModal = useTemplateRef('editSkinModal')
const selectCapeModal = useTemplateRef('selectCapeModal')
const uploadSkinModal = useTemplateRef('uploadSkinModal')

const notifications = injectNotificationManager()
const { handleError } = notifications

const settings = ref(await getSettings())
const skins = ref<Skin[]>([])
const capes = ref<Cape[]>([])

const accountsCard = inject('accountsCard') as Ref<typeof AccountsCard>
type SkinsPageUser = {
	access_token?: string
	refresh_token?: string
	profile?: {
		id?: string
		name?: string
		skins?: unknown[]
		capes?: unknown[]
	}
}

const currentUser = ref<SkinsPageUser | undefined>(undefined)
const currentUserId = ref<string | undefined>(undefined)

const username = computed(() => currentUser.value?.profile?.name ?? undefined)
const selectedSkin = ref<Skin | null>(null)
const defaultCape = ref<Cape>()

const originalSelectedSkin = ref<Skin | null>(null)
const originalDefaultCape = ref<Cape>()

const savedSkins = computed(() => {
	try {
		return filterSavedSkins(skins.value)
	} catch (error) {
		handleError(error as Error)
		return []
	}
})
const defaultSkins = computed(() => filterDefaultSkins(skins.value))

const currentCape = computed(() => {
	if (selectedSkin.value?.cape_id) {
		const overrideCape = capes.value.find((c) => c.id === selectedSkin.value?.cape_id)
		if (overrideCape) {
			return overrideCape
		}
	}
	return defaultCape.value
})

const skinTexture = computedAsync(async () => {
	if (selectedSkin.value?.texture) {
		return await get_normalized_skin_texture(selectedSkin.value)
	} else {
		return ''
	}
})
const capeTexture = computed(() => currentCape.value?.texture)
const skinVariant = computed(() => selectedSkin.value?.variant)
const skinNametag = computed(() =>
	settings.value.hide_nametag_skins_page ? undefined : username.value,
)

const isOnlineUser = computed(() => {
	if (!currentUser.value) return false

	// Check if user has offline tokens
	const hasOfflineToken =
		(currentUser.value.access_token && currentUser.value.access_token.startsWith('offline')) ||
		(currentUser.value.refresh_token && currentUser.value.refresh_token.startsWith('offline'))

	return !hasOfflineToken
})

const isElyByUser = computed(() => Boolean(currentUser.value?.refresh_token?.startsWith('elyby:')))

const isOfflineUser = computed(() => Boolean(currentUser.value) && !isOnlineUser.value)

function manageElyBySkins() {
	void openUrl('https://ely.by/skins')
}

let userCheckInterval: number | null = null

const deleteSkinModal = ref()
const skinToDelete = ref<Skin | null>(null)

function confirmDeleteSkin(skin: Skin) {
	skinToDelete.value = skin
	deleteSkinModal.value?.show()
}

async function deleteSkin() {
	if (!skinToDelete.value) return
	await remove_custom_skin(skinToDelete.value).catch(handleError)
	await loadSkins()
	skinToDelete.value = null
}

async function loadCapes() {
	try {
		// Don't load capes for offline users
		if (!isOnlineUser.value) {
			capes.value = []
			defaultCape.value = undefined
			originalDefaultCape.value = undefined
			return
		}

		// Ely.by capes are managed on ely.by, not through Mojang.
		if (isElyByUser.value) {
			capes.value = []
			defaultCape.value = undefined
			originalDefaultCape.value = undefined
			return
		}

		capes.value = (await get_available_capes()) ?? []
		defaultCape.value = capes.value.find((c) => c.is_equipped)
		originalDefaultCape.value = defaultCape.value
	} catch (error) {
		if (currentUser.value && error instanceof Error) {
			handleError(error)
		}
	}
}

async function loadSkins() {
	try {
		if (!isOnlineUser.value) {
			skins.value = []
			selectedSkin.value = null
			originalSelectedSkin.value = null
			return
		}

		// Ely.by skins are managed on ely.by, not through Mojang.
		if (isElyByUser.value) {
			skins.value = []
			selectedSkin.value = null
			originalSelectedSkin.value = null
			return
		}

		skins.value = (await get_available_skins()) ?? []
		generateSkinPreviews(skins.value, capes.value)
		selectedSkin.value = skins.value.find((s) => s.is_equipped) ?? null
		originalSelectedSkin.value = selectedSkin.value
	} catch (error) {
		if (currentUser.value && error instanceof Error) {
			handleError(error)
		}
	}
}

async function changeSkin(newSkin: Skin) {
	const previousSkin = selectedSkin.value
	const previousSkinsList = [...skins.value]

	skins.value = skins.value.map((skin) => {
		return {
			...skin,
			is_equipped: skin.texture_key === newSkin.texture_key,
		}
	})

	selectedSkin.value = skins.value.find((s) => s.texture_key === newSkin.texture_key) || null

	try {
		await equip_skin(newSkin)
		if (accountsCard.value) {
			await accountsCard.value.refreshValues()
		}
	} catch (error) {
		selectedSkin.value = previousSkin
		skins.value = previousSkinsList

		if ((error as { message?: string })?.message?.includes('429 Too Many Requests')) {
			notifications.addNotification({
				type: 'error',
				title: formatMessage(messages.slowDownTitle),
				text: formatMessage(messages.slowDownSkin),
			})
		} else {
			handleError(error as Error)
		}
	}
}

async function handleCapeSelected(cape: Cape | undefined) {
	const previousDefaultCape = defaultCape.value
	const previousCapesList = [...capes.value]

	capes.value = capes.value.map((c) => ({
		...c,
		is_equipped: cape ? c.id === cape.id : false,
	}))

	defaultCape.value = cape ? capes.value.find((c) => c.id === cape.id) : undefined

	try {
		await set_default_cape(cape)
	} catch (error) {
		defaultCape.value = previousDefaultCape
		capes.value = previousCapesList

		if ((error as { message?: string })?.message?.includes('429 Too Many Requests')) {
			notifications.addNotification({
				type: 'error',
				title: formatMessage(messages.slowDownTitle),
				text: formatMessage(messages.slowDownCape),
			})
		} else {
			handleError(error as Error)
		}
	}
}

async function onSkinSaved() {
	await Promise.all([loadCapes(), loadSkins()])
}

async function loadCurrentUser() {
	try {
		const defaultId = await get_default_user()
		currentUserId.value = defaultId

		const allAccounts = await users()
		currentUser.value = allAccounts.find((acc) => acc.profile.id === defaultId)
	} catch (e) {
		handleError(e as Error)
		currentUser.value = undefined
		currentUserId.value = undefined
	}
}

function getBakedSkinTextures(skin: Skin): RenderResult | undefined {
	const key = `${skin.texture_key}+${skin.variant}+${skin.cape_id ?? 'no-cape'}`
	return skinBlobUrlMap.get(key)
}

const loginModal = useTemplateRef('loginModal')

function login() {
	loginModal.value?.show()
}

async function onLoginSuccess() {
	trackEvent('AccountLogIn')
	await loadCurrentUser()
	if (isOnlineUser.value) {
		await Promise.all([loadCapes(), loadSkins()])
	}
	if (accountsCard?.value) {
		await accountsCard.value.refreshValues()
	}
}

function openUploadSkinModal(e: MouseEvent) {
	uploadSkinModal.value?.show(e)
}

function onSkinFileUploaded(buffer: ArrayBuffer) {
	const fakeEvent = new MouseEvent('click')
	const originalSkinTexUrl = `data:image/png;base64,` + arrayBufferToBase64(buffer)
	normalize_skin_texture(originalSkinTexUrl).then((skinTextureNormalized: Uint8Array) => {
		const skinTexUrl: SkinTextureUrl = {
			original: originalSkinTexUrl,
			normalized: `data:image/png;base64,` + arrayBufferToBase64(skinTextureNormalized),
		}
		if (editSkinModal.value && editSkinModal.value.shouldRestoreModal) {
			editSkinModal.value.restoreWithNewTexture(skinTexUrl)
		} else {
			editSkinModal.value?.showNew(fakeEvent, skinTexUrl)
		}
	})
}

function onUploadCanceled() {
	editSkinModal.value?.restoreModal()
}

watch(
	() => selectedSkin.value?.cape_id,
	() => {},
)

onMounted(() => {
	userCheckInterval = window.setInterval(checkUserChanges, 250)
})

onUnmounted(() => {
	if (userCheckInterval !== null) {
		window.clearInterval(userCheckInterval)
	}
})

async function checkUserChanges() {
	try {
		const defaultId = await get_default_user()
		if (defaultId !== currentUserId.value) {
			await loadCurrentUser()
			if (isOnlineUser.value) {
				await loadCapes()
				await loadSkins()
			}
		}
	} catch (error) {
		if (currentUser.value && error instanceof Error) {
			handleError(error)
		}
	}
}

// Load user first, then conditionally load skins and capes
await loadCurrentUser()
if (isOnlineUser.value) {
	await Promise.all([loadCapes(), loadSkins()])
}
</script>

<template>
	<LoginModal ref="loginModal" @login-success="onLoginSuccess" />
	<EditSkinModal
		ref="editSkinModal"
		:capes="capes"
		:default-cape="defaultCape"
		@saved="onSkinSaved"
		@deleted="() => loadSkins()"
		@open-upload-modal="openUploadSkinModal"
	/>
	<SelectCapeModal ref="selectCapeModal" :capes="capes" @select="handleCapeSelected" />
	<UploadSkinModal
		ref="uploadSkinModal"
		@uploaded="onSkinFileUploaded"
		@canceled="onUploadCanceled"
	/>
	<ConfirmModal
		ref="deleteSkinModal"
		:title="formatMessage(messages.deleteTitle)"
		:description="formatMessage(messages.deleteDescription)"
		:proceed-label="formatMessage(messages.deleteButton)"
		@proceed="deleteSkin"
	/>

	<div v-if="currentUser && isOnlineUser" class="p-4 skin-layout">
		<div class="preview-panel">
			<h1 class="m-0 text-2xl font-bold flex items-center gap-2">
				{{ formatMessage(messages.title) }}
				<span class="text-sm font-bold px-2 bg-brand-highlight text-brand rounded-full">
					{{ formatMessage(messages.beta) }}
				</span>
			</h1>
			<div class="preview-container">
				<SkinPreviewRenderer
					:cape-src="capeTexture"
					:texture-src="skinTexture || ''"
					:variant="skinVariant"
					:nametag="skinNametag"
					:initial-rotation="Math.PI / 8"
				>
					<template #subtitle>
						<ButtonStyled :disabled="!!selectedSkin?.cape_id">
							<button
								v-tooltip="
									selectedSkin?.cape_id ? formatMessage(messages.changeCapeTooltip) : undefined
								"
								:disabled="!!selectedSkin?.cape_id"
								@click="
									(e: MouseEvent) =>
										selectCapeModal?.show(
											e,
											selectedSkin?.texture_key,
											currentCape,
											skinTexture,
											skinVariant,
										)
								"
							>
								<UpdatedIcon />
								{{ formatMessage(messages.changeCape) }}
							</button>
						</ButtonStyled>
					</template>
				</SkinPreviewRenderer>
			</div>
		</div>

		<div class="skins-container">
			<div
				v-if="isElyByUser"
				class="flex flex-col items-start gap-3 rounded-xl bg-bg-raised p-4 text-sm"
			>
				<div class="flex flex-col gap-1">
					<span class="font-semibold text-contrast">{{ formatMessage(messages.elybyTitle) }}</span>
					<span class="text-secondary">{{ formatMessage(messages.elybyDescription) }}</span>
				</div>
				<ButtonStyled>
					<button @click="manageElyBySkins">
						<ExternalIcon />
						{{ formatMessage(messages.elybyManage) }}
					</button>
				</ButtonStyled>
			</div>
			<section v-if="!isElyByUser" class="flex flex-col gap-2 mt-1">
				<h2 class="text-lg font-bold m-0 text-primary">
					{{ formatMessage(messages.savedSkins) }}
				</h2>
				<div class="skin-card-grid">
					<SkinLikeTextButton class="skin-card" @click="openUploadSkinModal">
						<template #icon>
							<PlusIcon class="size-8" />
						</template>
						<span>{{ formatMessage(messages.addSkin) }}</span>
					</SkinLikeTextButton>

					<SkinButton
						v-for="skin in savedSkins"
						:key="`saved-skin-${skin.texture_key}`"
						class="skin-card"
						:forward-image-src="getBakedSkinTextures(skin)?.forwards"
						:backward-image-src="getBakedSkinTextures(skin)?.backwards"
						:selected="selectedSkin === skin"
						@select="changeSkin(skin)"
					>
						<template #overlay-buttons>
							<Button
								color="green"
								:aria-label="formatMessage(messages.editSkin)"
								class="pointer-events-auto"
								@click.stop="(e: MouseEvent) => editSkinModal?.show(e, skin)"
							>
								<EditIcon /> {{ formatMessage(messages.edit) }}
							</Button>
							<Button
								v-show="!skin.is_equipped"
								v-tooltip="formatMessage(messages.deleteSkin)"
								:aria-label="formatMessage(messages.deleteSkin)"
								color="red"
								class="!rounded-[100%] pointer-events-auto"
								icon-only
								@click.stop="() => confirmDeleteSkin(skin)"
							>
								<TrashIcon />
							</Button>
						</template>
					</SkinButton>
				</div>
			</section>

			<section v-if="!isElyByUser" class="flex flex-col gap-2 mt-6">
				<h2 class="text-lg font-bold m-0 text-primary">
					{{ formatMessage(messages.defaultSkins) }}
				</h2>
				<div class="skin-card-grid">
					<SkinButton
						v-for="skin in defaultSkins"
						:key="`default-skin-${skin.texture_key}`"
						class="skin-card"
						:forward-image-src="getBakedSkinTextures(skin)?.forwards"
						:backward-image-src="getBakedSkinTextures(skin)?.backwards"
						:selected="selectedSkin === skin"
						:tooltip="skin.name"
						@select="changeSkin(skin)"
					/>
				</div>
			</section>
		</div>
	</div>

	<div v-else class="flex items-center justify-center min-h-[50vh] pt-[25%]">
		<div
			class="bg-bg-raised card-shadow rounded-lg p-7 flex flex-col gap-5 shadow-md relative max-w-xl w-full mx-auto"
		>
			<img
				src="/fewrinth-logo.svg"
				alt="Fewrinth logo"
				class="absolute -top-28 right-8 md:right-20 h-28 w-auto"
			/>
			<div
				class="absolute top-0 left-0 w-full h-[1px] opacity-40 bg-gradient-to-r from-transparent via-brand to-transparent"
				style="
					background: linear-gradient(
						to right,
						transparent 2rem,
						var(--color-brand) calc(100% - 13rem),
						var(--color-brand) calc(100% - 5rem),
						transparent calc(100% - 2rem)
					);
				"
			></div>

			<div class="flex flex-col gap-5">
				<h1 class="text-3xl font-extrabold m-0">
					{{
						isOfflineUser
							? formatMessage(messages.offlineTitle)
							: formatMessage(messages.signInTitle)
					}}
				</h1>
				<p class="text-lg m-0">
					{{
						isOfflineUser
							? formatMessage(messages.offlineDescription)
							: formatMessage(messages.signInDescription)
					}}
				</p>
				<ButtonStyled color="brand">
					<button @click="login">
						<LogInIcon />
						{{
							isOfflineUser
								? formatMessage(messages.offlineButton)
								: formatMessage(messages.signInButton)
						}}
					</button>
				</ButtonStyled>
			</div>
		</div>
	</div>
</template>

<style lang="scss" scoped>
$skin-card-width: 155px;
$skin-card-gap: 4px;

.skin-layout {
	display: grid;
	grid-template-columns: minmax(0, 1fr) minmax(0, 2.5fr);
	gap: 2.5rem;

	@media (max-width: 700px) {
		grid-template-columns: 1fr;
	}
}

.preview-panel {
	top: 1.5rem;
	position: sticky;
	align-self: start;
	padding: 0.5rem;
	padding-top: 0;
}

.preview-container {
	height: 80vh;
	display: flex;
	align-items: center;
	justify-content: center;
	margin-left: calc((2.5rem / 2));

	@media (max-width: 700px) {
		height: 50vh;
	}
}

.skins-container {
	padding-top: 0.5rem;
}

.skin-card-grid {
	display: grid;
	grid-template-columns: repeat(3, 1fr);
	gap: $skin-card-gap;
	width: 100%;

	@media (min-width: 1300px) {
		grid-template-columns: repeat(4, 1fr);
	}

	@media (min-width: 1750px) {
		grid-template-columns: repeat(5, 1fr);
	}

	@media (min-width: 2050px) {
		grid-template-columns: repeat(6, 1fr);
	}
}

.skin-card {
	aspect-ratio: 0.95;
	border-radius: 10px;
	box-sizing: border-box;
	width: 100%;
	min-width: 0;
}
</style>
