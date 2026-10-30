---
title: Ely.by Accounts
description: Play Minecraft with an Ely.by account, complete with skins and capes.
sidebar:
  order: 3
---

[Ely.by](https://ely.by) is an alternative Minecraft authentication service with its own skin and cape system. Fewrinth
supports Ely.by accounts alongside Microsoft and offline accounts, so you can play with your Ely.by skin without a
Microsoft account.

## Signing in

1. Open the account menu in the sidebar.
2. Choose **Add account**.
3. Select **Ely.by Account**.
4. Enter your Ely.by username or email and your password.

If your Ely.by account has two-factor authentication enabled, Fewrinth asks for the code from your authenticator app and
retries the login automatically.

## Skins and capes

Fewrinth injects [authlib-injector](https://github.com/yushijinhun/authlib-injector) when launching an Ely.by instance,
so your Ely.by skin and cape load in-game automatically, both in single-player and on servers that use Ely.by. The
launcher also renders your Ely.by skin as your account avatar.

Your skin and cape are managed on [ely.by](https://ely.by/skins). The Skins page in Fewrinth shows your Ely.by skin and
links you there.

## Limitations

- Premium (online-mode) servers require a Microsoft account, just like with any other third-party authentication
  service.
- Fewrinth downloads and verifies authlib-injector on the first Ely.by launch, then caches it.
