import { createContext } from '@modrinth/ui'
import type { Ref } from 'vue'

import type { Skin } from '@/helpers/skins'

export interface MinecraftCredential {
	access_token?: string
	refresh_token?: string
	profile: {
		id: string
		name: string
	}
}

export interface MinecraftAccountsActions {
	readonly loginDisabled: boolean
	refreshValues: () => Promise<void>
	setEquippedSkin: (skin: Skin) => Promise<void>
	setLoginDisabled: (disabled: boolean) => void
	login: () => Promise<void>
}

export interface MinecraftAccountsState extends MinecraftAccountsActions {
	readonly accounts: MinecraftCredential[]
	readonly selectedAccount: MinecraftCredential | undefined
	readonly selectedAccountLabel: string
	readonly avatarUrl: string
	getAccountAvatarUrl: (account: MinecraftCredential) => string
	setAccount: (account: MinecraftCredential) => Promise<void>
	logout: (id: string) => Promise<void>
}

export const [injectMinecraftAccounts, provideMinecraftAccounts] = createContext<
	Readonly<Ref<MinecraftAccountsActions | null>>
>('root', 'minecraftAccounts')
