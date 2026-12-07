<script lang="ts">
  import axios from "axios";
  import { goto } from "$app/navigation";
  import { onMount, tick } from "svelte";
  import { toast } from "@zerodevx/svelte-toast";
  import { getProfile, type ManagedUser, type Role } from "../../server/user";
  import { showToastOnError } from "../../util/errorParser";

  let accountId = $state<number | null>(null);
  let users = $state<ManagedUser[]>([]);
  let devices = $state<GetDeviceRes[]>([]);
  let selectedId = $state<number | null>(null);
  let selected = $derived(users.find((user) => user.id === selectedId));
  let addingAccount = $state(false);
  let addButton = $state<HTMLButtonElement>();
  let userNameInput = $state<HTMLInputElement>();
  let userName = $state("");
  let password = $state("");
  let role = $state<Role>("user");
  let loading = $state(true);
  let busy = $state(false);

  async function loadManagement() {
    const [accounts, inventory] = await Promise.all([
      axios.get<ManagedUser[]>("/users"),
      axios.get<GetDeviceRes[]>("/devices")
    ]);
    users = accounts.data;
    devices = inventory.data;
  }

  onMount(showToastOnError(async () => {
    const profile = await getProfile();
    if (profile.role !== "admin") {
      await goto("/main", { replaceState: true });
      return;
    }
    await loadManagement();
    accountId = profile.id;
  }, () => loading = false));

  const mutate = (action: () => Promise<void>) => showToastOnError(async () => {
    busy = true;
    await action();
    await loadManagement();
  }, () => busy = false)();

  async function openAddAccount() {
    selectedId = null;
    addingAccount = true;
    await tick();
    userNameInput?.focus();
  }

  function resetAddAccount() {
    addingAccount = false;
    userName = "";
    password = "";
    role = "user";
  }

  function closeAddAccount() {
    resetAddAccount();
    addButton?.focus();
  }

  function selectUser(user: ManagedUser) {
    resetAddAccount();
    selectedId = user.id;
  }

  async function addUser(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    await mutate(async () => {
      await axios.post("/users", { user_name: userName, password, role });
      resetAddAccount();
      toast.push("Account created.");
    });
    if (!addingAccount) {
      await tick();
      addButton?.focus();
    }
  }

  function deleteUser(user: ManagedUser) {
    if (busy || !confirm(`Delete the account "${user.user_name}"?`)) return;
    void mutate(async () => {
      await axios.delete(`/users/${user.id}`);
      if (selectedId === user.id) selectedId = null;
      toast.push("Account deleted.");
    });
  }

  function toggleAssignment(user: ManagedUser, deviceId: number, assigned: boolean) {
    if (busy) return;
    const url = `/users/${user.id}/devices/${deviceId}`;
    void mutate(async () => {
      if (assigned) await axios.delete(url);
      else await axios.put(url);
    });
  }
</script>

<svelte:head><title>Manage Users | Lightweight WOL WebUI</title></svelte:head>

<main class="management device-page-background">
  <header>
    <h1>Manage Users</h1>
    <a class="action-button secondary" href="/main">
      <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24"
           fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"
           stroke-linejoin="round" aria-hidden="true">
        <path d="M19 12H5m7 7-7-7 7-7" />
      </svg>
      Back to Devices
    </a>
  </header>

  {#if loading}
    <p role="status">Loading accounts…</p>
  {:else if accountId !== null}
    <div class="management-layout">
      <section class="card" aria-labelledby="accounts-heading">
        <div class="section-heading">
          <h2 id="accounts-heading">Accounts</h2>
          <button class="add-button" type="button" aria-label="Add Account" aria-expanded={addingAccount}
                  aria-controls="account-details" bind:this={addButton} disabled={busy}
                  onclick={openAddAccount}>+</button>
        </div>
        <ul>
          {#each users as user (user.id)}
            <li>
              <button class="account-select" type="button" aria-pressed={selectedId === user.id}
                      aria-controls="account-details" disabled={busy} onclick={() => selectUser(user)}>
                <strong>{user.user_name}</strong>
                <small>{user.role}{user.id === accountId ? " · You" : ""}</small>
                {#if user.role === "user"}
                  <small>Devices ({user.device_ids.length})</small>
                {/if}
              </button>
              {#if user.id !== accountId}
                <button class="delete" type="button" aria-label={`Delete ${user.user_name}`}
                        disabled={busy} onclick={() => deleteUser(user)}>Delete</button>
              {/if}
            </li>
          {/each}
        </ul>
      </section>

      <div class="card">
        <div id="account-details">
          {#if addingAccount}
            <section aria-labelledby="add-account-heading">
              <div class="section-heading">
                <h2 id="add-account-heading">Add Account</h2>
                <button type="button" disabled={busy} onclick={closeAddAccount}>Close</button>
              </div>
              <form class="common-form" onsubmit={addUser}>
                <div class="form-group">
                  <label for="user-name">Username</label>
                  <input id="user-name" bind:this={userNameInput} bind:value={userName} required
                         autocomplete="off" disabled={busy} />
                </div>
                <div class="form-group">
                  <label for="user-password">Password</label>
                  <input id="user-password" type="password" bind:value={password} required minlength="8"
                         autocomplete="new-password" disabled={busy} />
                </div>
                <div class="form-group">
                  <label for="user-role">Role</label>
                  <select id="user-role" bind:value={role} disabled={busy}>
                    <option value="user">User</option>
                    <option value="admin">Admin</option>
                  </select>
                </div>
                <button class="action-button" type="submit" disabled={busy}>Add Account</button>
              </form>
            </section>
          {:else if selected}
            {@const account = selected}
            <section aria-labelledby="devices-heading">
              <h2 id="devices-heading">Devices for {account.user_name}</h2>
              {#if devices.length === 0}
                <p>No devices registered.</p>
              {:else}
                <ul>
                  {#each devices as device (device.id)}
                    {@const assigned = account.device_ids.includes(device.id)}
                    <li>
                      <div class="device">
                        <strong>{device.name}</strong>
                        <small>{device.mac}</small>
                      </div>
                      {#if account.role === "user"}
                        <button type="button" aria-label={`${assigned ? "Unassign" : "Assign"} ${device.name}`}
                                disabled={busy} onclick={() => toggleAssignment(account, device.id, assigned)}>
                          {assigned ? "Unassign" : "Assign"}
                        </button>
                      {/if}
                    </li>
                  {/each}
                </ul>
              {/if}
            </section>
          {/if}
        </div>
      </div>
    </div>
  {/if}
</main>

<style lang="scss">
  .management {
    box-sizing: border-box;
    padding: 36px max(20px, calc((100% - 1280px) / 2));
  }

  header, li, .section-heading {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 12px;
  }

  header, li, .section-heading {
    justify-content: space-between;
  }

  header { margin-bottom: 20px; }
  h1, h2 { margin: 0; }
  h2 { font-size: 20px; margin-bottom: 16px; overflow-wrap: anywhere; }
  header a { text-decoration: none; }

  .management-layout {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
    gap: 20px;
  }

  .card {
    padding: 24px;
    background: var(--color-white);
    border: 2px solid var(--color-border);
    border-radius: 12px;
  }

  .section-heading { margin-bottom: 16px; }
  .section-heading h2 { margin-bottom: 0; }

  select, button:where(:not(.action-button)) {
    padding: 9px 12px;
    border: 1px solid var(--color-border);
    border-radius: 6px;
    background: var(--color-white);
    color: var(--color-black);
    font: inherit;
  }

  button:not(:disabled) { cursor: pointer; }
  button:disabled { opacity: 0.6; }

  .add-button {
    width: 40px;
    height: 40px;
    padding: 0;
    font-size: 24px;
  }

  ul {
    list-style: none;
    padding: 0;
    margin: 0;
  }

  li {
    padding: 12px 0;
    border-top: 1px solid var(--color-border);
  }

  .account-select, .device {
    display: grid;
    gap: 4px;
    overflow-wrap: anywhere;
    min-width: 0;
  }

  .account-select {
    flex: 1;
    text-align: left;
  }

  .account-select[aria-pressed="true"] {
    border-color: var(--color-black);
    background: var(--color-light-gray);
  }

  small { color: var(--color-dark-gray); }
  .delete { color: #b91c1c; }

  @media (max-width: 640px) {
    .management-layout { grid-template-columns: minmax(0, 1fr); }
    .card { padding: 16px; }
  }
</style>
