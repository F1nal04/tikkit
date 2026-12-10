# Changelog

## [1.0.0](https://github.com/F1nal04/tikkit/compare/web-v0.1.0...web-v1.0.0) (2026-12-10)


### ⚠ BREAKING CHANGES

* TRUST_PROXY_HEADERS=true now stops the API at startup. The old switch trusted X-Forwarded-For from any peer. Remove it and set TRUSTED_PROXIES to the reverse proxy's and web server's addresses or networks (e.g. TRUSTED_PROXIES=172.30.0.0/24 on a fixed Compose subnet; nothing wider than IPv4 /8 or IPv6 /16). TRUST_PROXY_HEADERS=false is still accepted and means no proxy is trusted. See docs/configuration.md#upgrading.

### Features

* add Admin reports with drill-downs and bounded CSV export ([#121](https://github.com/F1nal04/tikkit/issues/121)) ([ff6a5b4](https://github.com/F1nal04/tikkit/commit/ff6a5b420bee3e5d2f64ee5d5a581c4483589fab))
* add admin-managed BYOK AI configuration ([#111](https://github.com/F1nal04/tikkit/issues/111)) ([26138ed](https://github.com/F1nal04/tikkit/commit/26138edfa3d5967b2f4e125d3503345b1b6f77a4))
* add AI usage budgets, privacy controls, and operational safeguards ([#113](https://github.com/F1nal04/tikkit/issues/113)) ([0c9d698](https://github.com/F1nal04/tikkit/commit/0c9d698c0a2605bbbbe2e39f72ed1cbe63ba4943))
* add encrypted backups, isolated restore, and the restore drill ([#125](https://github.com/F1nal04/tikkit/issues/125)) ([9246d8c](https://github.com/F1nal04/tikkit/commit/9246d8c4765e97470f917952dae32300b66a8bdb))
* add idempotent AI decisions and final AI-solved records ([#115](https://github.com/F1nal04/tikkit/issues/115)) ([04a0c71](https://github.com/F1nal04/tikkit/commit/04a0c71208c3161ddb00b29fb8b6744046bba243))
* add retention policy, personal-data export, and account anonymization ([#122](https://github.com/F1nal04/tikkit/issues/122)) ([a4b4820](https://github.com/F1nal04/tikkit/commit/a4b4820cb2ad340cd58365cfc356df25e3a9fdbf))
* add structured logs, private metrics, and alert rules ([#118](https://github.com/F1nal04/tikkit/issues/118)) ([173060d](https://github.com/F1nal04/tikkit/commit/173060da6275adbfa93bc58c608e87a6657085d7))
* add the append-only audit log with Admin search and export ([#120](https://github.com/F1nal04/tikkit/issues/120)) ([9c592ea](https://github.com/F1nal04/tikkit/commit/9c592ea10e2ea132c05253f0959682da3a06e2a7)), closes [#42](https://github.com/F1nal04/tikkit/issues/42)
* add the read-only Admin submission view ([#117](https://github.com/F1nal04/tikkit/issues/117)) ([d283120](https://github.com/F1nal04/tikkit/commit/d2831203bc94578dcc51238f1ac60950260841d4))
* **api:** auto-close unconfirmed staff resolutions after the confirmation deadline ([e51afa3](https://github.com/F1nal04/tikkit/commit/e51afa3713bafb37999eb73e4a1e2bbd51f80a07))
* **api:** run persisted AI suggestion attempts before operator routing ([#114](https://github.com/F1nal04/tikkit/issues/114)) ([8450cd1](https://github.com/F1nal04/tikkit/commit/8450cd12b0938613f75e4b4f9a24a328256427b5))
* harden the web/API boundary and add the authorization matrix ([#123](https://github.com/F1nal04/tikkit/issues/123)) ([5710679](https://github.com/F1nal04/tikkit/commit/5710679a1cafadd11ee98b772f6d69f71c950834))
* package production containers, Compose deployment, and release delivery ([#124](https://github.com/F1nal04/tikkit/issues/124)) ([477e41a](https://github.com/F1nal04/tikkit/commit/477e41a7378acb02603519947581d6b64d5585d6))
* role permission matrix, ticket policy, and last-admin protection ([34d2166](https://github.com/F1nal04/tikkit/commit/34d2166b7d7eb79ab14202f106a8781f63c67d20))
* **web:** accessibility, responsiveness, and failure-recovery pass ([#127](https://github.com/F1nal04/tikkit/issues/127)) ([874e0bb](https://github.com/F1nal04/tikkit/commit/874e0bb0076719605acaf1dc16a61428484f108e))
* **web:** add dispatch, claim, and assignment controls to the staff ticket page ([a2fb6de](https://github.com/F1nal04/tikkit/commit/a2fb6de4ab3b3021e131d412d390a8cdc7f5696b))
* **web:** add invitation, recovery, profile, and admin account pages ([2747a9a](https://github.com/F1nal04/tikkit/commit/2747a9a6d8b4772e33fb95628a6ca2f005e7695a))
* **web:** add localized admin management screens ([0c35c20](https://github.com/F1nal04/tikkit/commit/0c35c20dacb35771f0c8ec6246ccf5807fa69c54))
* **web:** add notification bell, inbox page, and preferences ([7f14a0a](https://github.com/F1nal04/tikkit/commit/7f14a0acf5839580f88f00b75d1ec103569c72dd))
* **web:** add operator ticket detail with replies, notes, resolution proposals, and priority changes ([8a5a901](https://github.com/F1nal04/tikkit/commit/8a5a9018efbd39ac1bbfdba5917044b23511afdd))
* **web:** add queue search, saved views, and bulk actions with per-ticket results ([ede387c](https://github.com/F1nal04/tikkit/commit/ede387cce3af170cb23da735587427ccf5b00deb))
* **web:** add requester ticket history and detail workflows ([689b259](https://github.com/F1nal04/tikkit/commit/689b259507bf39fa6f47570b12c1332afb45d6a0))
* **web:** add role-aware app shells, route guards, and shared accessible controls ([3d68ed4](https://github.com/F1nal04/tikkit/commit/3d68ed4809a22677377146fa6755c4ad5211e4bd))
* **web:** add setup, login, and logout pages with session-aware layout ([9fa6fe4](https://github.com/F1nal04/tikkit/commit/9fa6fe4d433cdc24932caeb42cb2184660284812))
* **web:** add the Admin page for outbound SMTP ([380f36b](https://github.com/F1nal04/tikkit/commit/380f36bd0383b10827ca4ad8ce08bdc74f0d66e7))
* **web:** admin ticket catalog page for categories, priorities, and conditional fields ([8cbe07f](https://github.com/F1nal04/tikkit/commit/8cbe07f56eb2ceb2b00d183aa69cc2a72db59b85))
* **web:** English and German ticket status and closure reason labels ([0550ed0](https://github.com/F1nal04/tikkit/commit/0550ed0fdb1631e835a67cf1780b823578d9344d))
* **web:** guide requesters through the AI suggestion step ([#116](https://github.com/F1nal04/tikkit/issues/116)) ([effb6b2](https://github.com/F1nal04/tikkit/commit/effb6b276a128db83afd8a52387a48daba419370))
* **web:** migrate frontend to SvelteKit ([02b62e1](https://github.com/F1nal04/tikkit/commit/02b62e1a0360390c86fd88ad2da5f5da2a8a4539))
* **web:** migrate frontend to SvelteKit ([35875cb](https://github.com/F1nal04/tikkit/commit/35875cb82843281c46d72083d3957ba74984c246))
* **web:** operator queue workspace with tabs, filters, pagination, and retry ([6286c04](https://github.com/F1nal04/tikkit/commit/6286c0444701206437adc587f4f2ba276eb1044e))
* **web:** refresh staff queue and ticket pages from polled change markers ([63d2bab](https://github.com/F1nal04/tikkit/commit/63d2babe5763215c2637eba3ac6bde35fe10747b))
* **web:** restore tailwind-merge and raise the queue JS budget to 200 KiB ([#157](https://github.com/F1nal04/tikkit/issues/157)) ([42c2fab](https://github.com/F1nal04/tikkit/commit/42c2fabb692df8dc6b22fc8cbee5c7ea82b2e909))
* **web:** restyle the UI with shadcn-svelte and Tailwind ([#152](https://github.com/F1nal04/tikkit/issues/152)) ([44bda82](https://github.com/F1nal04/tikkit/commit/44bda826f3353cb70444b378698247c900191b9f))
* **web:** screenshot picker with upload, preview, and removal ([d255836](https://github.com/F1nal04/tikkit/commit/d2558360ada8dfdb7efbfa4fb78952afb673e3d2))
* **web:** shared ticket form with conditional fields, draft autosave, and idempotent submission ([a0cfb2e](https://github.com/F1nal04/tikkit/commit/a0cfb2e28587a7d0fd3e0dada67fdf58e2157ce6))
* **web:** show the automatic-closure reason on the staff ticket page ([aa25aed](https://github.com/F1nal04/tikkit/commit/aa25aed3448d0326a8004263c974080f7d7dbcbd))
* **web:** tell Admins that the first priority level sorts first in queues ([0573c45](https://github.com/F1nal04/tikkit/commit/0573c45b86c3b2c0f8985381f15d9d3165c8974c))
* **web:** translate active_team_lead and make conflict text generic ([bada180](https://github.com/F1nal04/tikkit/commit/bada18084168fd666602a99cdf901c054fc24775))


### Bug Fixes

* **api:** cap the stored size of re-encoded screenshots ([#167](https://github.com/F1nal04/tikkit/issues/167)) ([446b4a3](https://github.com/F1nal04/tikkit/commit/446b4a3d5921cbbdce11840ed0490b81f547c6aa))
* **web:** adapt operator detail to the rebased stack ([62f4059](https://github.com/F1nal04/tikkit/commit/62f405978a3bd1850183d0ae284f0415ec06c579))
* **web:** clarify not_found and last_active_admin error texts ([e1cca36](https://github.com/F1nal04/tikkit/commit/e1cca36aac31b9474aeb8bcf12d80b6b117c14cc))
* **web:** drop in-flight polls when leaving a staff page ([1903d2d](https://github.com/F1nal04/tikkit/commit/1903d2d238050785eee1218eaa52813bd0e377b3))
* **web:** forward only the session cookie to the API during SSR ([edab9f9](https://github.com/F1nal04/tikkit/commit/edab9f9f3ee9646a20e754f8a20256ab28fa002b))
* **web:** guard encoded routes and preserve form state on failures ([f21e0be](https://github.com/F1nal04/tikkit/commit/f21e0bea3a4e7ae9a1635dbcd8fb0329cce11004))
* **web:** harden SSR caching, locale negotiation, and API forwarding ([c534c60](https://github.com/F1nal04/tikkit/commit/c534c606fb8ea30f8dff3336791ddd1b654195d8))
* **web:** integrate admin management into app shell ([d79b474](https://github.com/F1nal04/tikkit/commit/d79b474009fd170496951c76a96acaaadcb02793))
* **web:** integrate SMTP settings into app shell ([a19c89a](https://github.com/F1nal04/tikkit/commit/a19c89aac8487a3f6c5367f1b9bfb8cb2e22adc4))
* **web:** integrate ticket catalog into app shell ([2c369f5](https://github.com/F1nal04/tikkit/commit/2c369f50db2fea6902af3072ab94d22fd39a83a4))
* **web:** keep the page during an API outage instead of redirecting to login ([#166](https://github.com/F1nal04/tikkit/issues/166)) ([71415bf](https://github.com/F1nal04/tikkit/commit/71415bfc5e18a7b3a6d94bde62a60dd07c4f0fd8))
* **web:** load screenshot metadata through the shared session-aware API client ([2f55428](https://github.com/F1nal04/tikkit/commit/2f554285ec6b1d474951946eec7b1313796740fa))
* **web:** preserve unsent resolution drafts across staff actions ([9916f3b](https://github.com/F1nal04/tikkit/commit/9916f3b1cfe76cc7876dc59f79d783fd50a186a6))
* **web:** send Referrer-Policy: no-referrer so page tokens never leak ([610cbf4](https://github.com/F1nal04/tikkit/commit/610cbf43693cb53ac41b6de371c1c9670142ee1b))
* **web:** show AI-solved suggestion as unavailable instead of stored text ([07700a9](https://github.com/F1nal04/tikkit/commit/07700a9f7c64e3cffab3de6c6561be1ec516eb73))
* **web:** style admin catalog textareas through the shared form rule ([7d11de5](https://github.com/F1nal04/tikkit/commit/7d11de5c249fd7d1e5db5b722f903c636584ca68))
* **web:** submit only the intake the ticket form still shows ([0867e5c](https://github.com/F1nal04/tikkit/commit/0867e5cb017df1a8c874595c1c52f1c437ea1b3e))
* **web:** treat the SMTP username as write-only ([8e6416f](https://github.com/F1nal04/tikkit/commit/8e6416f8103b0df582fe84505766bcd82ddbe1d8))
* **web:** wrap long single-word headings on narrow screens ([6eebfb6](https://github.com/F1nal04/tikkit/commit/6eebfb6a57e49768854f769ef986328f931580f6))
