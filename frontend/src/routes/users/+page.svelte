<script lang="ts">
  import axios from "axios";
  import { goto } from "$app/navigation";
  import { onMount } from "svelte";
  import { toast } from "@zerodevx/svelte-toast";
  import { getProfile, type ManagedUser, type Role } from "../../server/user";
  import { showToastOnError } from "../../util/errorParser";

  let accountId = $state<number | null>(null);
  let users = $state<ManagedUser[]>([]);
  let devices = $state<GetDeviceRes[]>([]);
  let selectedId = $state<number | null>(null);
  let selected = $derived(users.find((user) => user.id === selectedId));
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

  function addUser(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    void mutate(async () => {
      await axios.post("/users", { user_name: userName, password, role });
      userName = "";
      password = "";
      role = "user";
      toast.push("Account created.");
    });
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

<main class="management">
  <header>
    <h1>Manage Users</h1>
    <a href="/main">Back to Devices</a>
  </header>

  {#if loading}
    <p role="status">Loading accounts…</p>
  {:else if accountId !== null}
    <section class="card">
      <h2>Add Account</h2>
      <form class="common-form" onsubmit={addUser}>
        <div class="form-group">
          <label for="user-name">Username</label>
          <input id="user-name" bind:value={userName} required autocomplete="off" disabled={busy} />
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

    <section class="card">
      <h2>Accounts</h2>
      <ul>
        {#each users as user (user.id)}
          <li>
            <div class="account">
              <strong>{user.user_name}</strong>
              <small>{user.role}{user.id === accountId ? " · You" : ""}</small>
            </div>
            <div class="controls">
              {#if user.role === "user"}
                <button type="button" aria-pressed={selectedId === user.id} disabled={busy}
                        onclick={() => selectedId = selectedId === user.id ? null : user.id}>
                  Devices ({user.device_ids.length})
                </button>
              {/if}
              {#if user.id !== accountId}
                <button class="delete" type="button" disabled={busy} onclick={() => deleteUser(user)}>Delete</button>
              {/if}
            </div>
          </li>
        {/each}
      </ul>
    </section>

    {#if selected}
      {@const account = selected}
      <section class="card">
        <h2>Devices for {account.user_name}</h2>
        {#if devices.length === 0}
          <p>No devices registered.</p>
        {:else}
          <ul>
            {#each devices as device (device.id)}
              {@const assigned = account.device_ids.includes(device.id)}
              <li>
                <div class="account">
                  <strong>{device.name}</strong>
                  <small>{device.mac}</small>
                </div>
                <button type="button" aria-label={`${assigned ? "Unassign" : "Assign"} ${device.name}`} disabled={busy}
                        onclick={() => toggleAssignment(account, device.id, assigned)}>
                  {assigned ? "Unassign" : "Assign"}
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {/if}
  {/if}
</main>

<style lang="scss">
  .management {
    max-width: 820px;
    margin: 0 auto;
    padding: 36px 20px;
  }

  header, li, .controls {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 12px;
  }

  header, li {
    justify-content: space-between;
  }

  header { margin-bottom: 20px; }
  h1, h2 { margin: 0; }
  h2 { font-size: 20px; margin-bottom: 16px; }
  a { color: var(--color-black); }

  .card {
    margin-bottom: 20px;
    padding: 24px;
    background: var(--color-white);
    border: 2px solid var(--color-border);
    border-radius: 12px;
  }

  select, li button {
    padding: 9px 12px;
    border: 1px solid var(--color-border);
    border-radius: 6px;
    background: var(--color-white);
    color: var(--color-black);
    font: inherit;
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

  .account {
    display: grid;
    gap: 4px;
    overflow-wrap: anywhere;
    min-width: 0;
  }

  small { color: var(--color-dark-gray); }
  li button:not(:disabled) { cursor: pointer; }
  li button:disabled { opacity: 0.6; }
  li button[aria-pressed="true"] { border-color: var(--color-black); }
  .delete { color: #b91c1c; }
</style>
