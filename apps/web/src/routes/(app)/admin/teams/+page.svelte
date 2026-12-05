<script lang="ts">
  import { messages } from '#lib/i18n.ts'
  import TeamEditor from './TeamEditor.svelte'
  import type { PageProps } from './$types'

  let { data }: PageProps = $props()
  let t = $derived(messages[data.locale])
</script>

<svelte:head><title>{t.teamsTitle}</title></svelte:head>

<h1>{t.teamsTitle}</h1>
<p class="text-muted-foreground">{t.separateAccounts}</p>
<p class="hint">{t.leadProtection}</p>
<div class="bg-card mt-6 max-w-2xl rounded-xl border p-5 shadow-xs sm:p-6">
  <h2 class="mt-0">{t.createTeam}</h2>
  <TeamEditor accounts={data.accounts} locale={data.locale} />
</div>
{#each data.teams as team (team.id)}
  <section aria-label={team.name} class="bg-card mt-6 max-w-2xl rounded-xl border p-5 shadow-xs sm:p-6">
    <h2 class="mt-0">{team.name} {#if team.archived}<small class="text-muted-foreground font-normal">({t.archived})</small>{/if}</h2>
    {#key `${team.id}:${team.archived}:${team.lead_account_id}`}
      <TeamEditor {team} accounts={data.accounts} locale={data.locale} />
    {/key}
  </section>
{:else}<p class="text-muted-foreground mt-6">{t.noTeams}</p>{/each}
<p class="actions mt-4">
  <a href="/admin/teams">{t.firstPage}</a>
  {#if data.nextCursor}<a href={`?cursor=${encodeURIComponent(data.nextCursor)}`}>{t.nextPage}</a>{/if}
</p>

