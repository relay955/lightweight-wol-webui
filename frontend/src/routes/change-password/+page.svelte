<script lang="ts">
  import axios from "axios";
  import { goto } from "$app/navigation";
  import { toast } from "@zerodevx/svelte-toast";
  import { onMount } from "svelte";
  import { checkIsAuthenticated } from "../../util/loginManager";

  let currentPassword = $state("");
  let newPassword = $state("");
  let confirmation = $state("");
  let isSubmitting = $state(false);

  onMount(() => {
    if (!checkIsAuthenticated()) void goto("/login", { replaceState: true });
  });

  /** 확인 입력을 검증하고 비밀번호 변경을 요청합니다. */
  async function submitPassword(event: SubmitEvent) {
    event.preventDefault();
    if (isSubmitting) return;
    if (newPassword !== confirmation) {
      toast.push("New passwords do not match.");
      return;
    }

    isSubmitting = true;
    try {
      await axios.put("/profile/password", {
        current_password: currentPassword,
        new_password: newPassword
      });
      toast.push("Password changed.");
      await goto("/main");
    } catch (error) {
      const response = axios.isAxiosError<{msg?: string}>(error) ? error.response : undefined;
      if (response?.status === 401) return;
      const message = response && response.status < 500 ? response.data?.msg : undefined;
      toast.push(message ?? "Could not change your password. Please try again.");
    } finally {
      isSubmitting = false;
    }
  }
</script>

<div class="auth-container">
  <div class="auth-card">
    <h1 class="page-title">Change Password</h1>
    <p class="page-subtitle">Use at least 8 characters for your new password.</p>

    <form class="common-form" onsubmit={submitPassword}>
      <div class="form-group">
        <label for="current-password">Current Password</label>
        <input id="current-password" type="password" autocomplete="current-password"
               bind:value={currentPassword} required disabled={isSubmitting} />
      </div>
      <div class="form-group">
        <label for="new-password">New Password</label>
        <input id="new-password" type="password" autocomplete="new-password"
               bind:value={newPassword} minlength="8" required disabled={isSubmitting} />
      </div>
      <div class="form-group">
        <label for="confirm-password">Confirm New Password</label>
        <input id="confirm-password" type="password" autocomplete="new-password"
               bind:value={confirmation} required disabled={isSubmitting} />
      </div>
      <button class="action-button" type="submit" disabled={isSubmitting}>Change Password</button>
      <button class="action-button secondary" type="button" onclick={() => goto("/main")} disabled={isSubmitting}>Cancel</button>
    </form>
  </div>
</div>

<style lang="scss">
  @use '../../globalstyles/auth';
</style>
