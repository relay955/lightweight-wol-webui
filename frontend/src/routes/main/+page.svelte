<script lang="ts">
  import axios from "axios";
  import {showToastOnError} from "../../util/errorParser";
  import {onMount} from "svelte";
  import {toast} from "@zerodevx/svelte-toast";
  import {goto} from "$app/navigation";
  import Cookies from "universal-cookie";
  import { getProfile } from "../../server/user";
  
  let devices: GetDeviceRes[] = $state([]);
  let isAdmin = $state(false);
  let isLoading = $state(true);
  let isRefreshing = false;
  let shutdownRequests: number[] = $state([]);

  const copyAuthkey = (authkey: string) => showToastOnError(async () => {
    if (!navigator.clipboard) throw new Error('Clipboard requires HTTPS or localhost.');
    await navigator.clipboard.writeText(authkey);
    toast.push('Auth key copied.');
  })();

  // 장치 목록 불러오기
  const loadDevices = async () => {
    if (isRefreshing) return;
    isRefreshing = true;
    await showToastOnError(async () => {
      const res = await axios.get<GetDeviceRes[]>('/devices');
      devices = res.data;
    }, () => {
      isLoading = false;
      isRefreshing = false;
    })();
  };

  // Delete device
  const deleteDevice = (id: number) => showToastOnError(async () => {
    if (!confirm('Are you sure you want to delete this device?')) return;
    await axios.delete(`/device/${id}`);
    toast.push('Device has been deleted.');
    await loadDevices();
  })();

  // Move device order
  const moveDevice = (id: number, direction: 'up' | 'down') => showToastOnError(async () => {
    await axios.put(`/device/move`, { id,direction });
    await loadDevices();
  })();

  // Wake device
  const wakeDevice = (id: number) => showToastOnError(async () => {
    await axios.post(`/device/wake/${id}`);
    toast.push('WOL packet sent.');
  })();

  const shutdownDevice = (id: number) => showToastOnError(async () => {
    if (shutdownRequests.includes(id)) return;
    shutdownRequests = [...shutdownRequests, id];
    await axios.post(`/device/shutdown/${id}`);
    toast.push('컴퓨터 종료 요청이 수락되었습니다.');
  }, () => shutdownRequests = shutdownRequests.filter(requestId => requestId !== id))();

  onMount(() => {
    void showToastOnError(async () => {
      isAdmin = (await getProfile()).role === "admin";
    })();
    loadDevices();
    const interval = window.setInterval(loadDevices, 2000);
    return () => window.clearInterval(interval);
  });

  const onClickLogout = () => {
    const cookie = new Cookies();
    cookie.remove("accessToken", { path: "/" });
    cookie.remove("refreshToken", { path: "/" });
    goto('/login');
  }
</script>

<div class="main-container device-page-background">
  <div class="main-content">
    <!-- 헤더 섹션 -->
    <div class="header-section">
      <div class="title-area">
        <h1 class="main-title">WOL Devices</h1>
        <p class="main-subtitle">Wake-on-LAN Device Management</p>
      </div>
      <div class="header-actions">
        {#if isAdmin}
          <button class="add-button action-button" onclick={() => goto('/edit')}>
            <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <line x1="12" y1="5" x2="12" y2="19"></line>
              <line x1="5" y1="12" x2="19" y2="12"></line>
            </svg>
            Add Device
          </button>
          <button class="icon-button" onclick={() => goto('/users')} aria-label="Manage Users" title="Manage Users">
            <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <circle cx="9" cy="7" r="4"></circle>
              <path d="M2 21v-2a4 4 0 0 1 4-4h6a4 4 0 0 1 4 4v2M16 3.1a4 4 0 0 1 0 7.8M22 21v-2a4 4 0 0 0-3-3.9"></path>
            </svg>
          </button>
        {/if}
        <button class="icon-button" onclick={() => goto('/change-password')} aria-label="Change Password" title="Change Password">
          <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="4" y="11" width="16" height="10" rx="2"></rect>
            <path d="M8 11V7a4 4 0 0 1 8 0v4M12 15v2"></path>
          </svg>
        </button>
        <button class="icon-button" onclick={onClickLogout} aria-label="Logout" title="Logout">
          <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"></path>
            <polyline points="16 17 21 12 16 7"></polyline>
            <line x1="21" y1="12" x2="9" y2="12"></line>
          </svg>
        </button>
      </div>
    </div>

    <!-- Loading State -->
    {#if isLoading}
      <div class="checking-container">
        <span class="spinner large"></span>
        <p class="checking-text">Loading device list...</p>
      </div>
    {:else if devices.length === 0}
      <!-- Empty State -->
      <div class="empty-state">
        <svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
          <rect x="2" y="7" width="20" height="14" rx="2" ry="2"></rect>
          <path d="M16 21V5a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16"></path>
        </svg>
        <h3>{isAdmin ? "No devices registered" : "No devices assigned"}</h3>
        {#if isAdmin}<p>Add a new WOL device to get started.</p>{/if}
      </div>
    {:else}
      <!-- Device List -->
      <div class="devices-list">
        {#each devices as device (device.id)}
          {@const authkey = device.authkey}
          <div class="device-card">
            <div class="device-info">
              <div class="device-icon">
                <svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <rect x="2" y="7" width="20" height="14" rx="2" ry="2"></rect>
                  <path d="M16 21V5a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16"></path>
                </svg>
              </div>
              <div class="device-details">
                <h3 class="device-name">
                  <span class="connection-status" class:connected={device.connected}
                        role="img" aria-label={device.connected ? 'Agent connected' : 'Agent disconnected'}
                        title={device.connected ? 'Agent connected' : 'Agent disconnected'}></span>
                  <span class="name-text">{device.name}</span>
                </h3>
                <p class="device-mac">
                  <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                    <rect x="5" y="2" width="14" height="20" rx="2" ry="2"></rect>
                    <line x1="12" y1="18" x2="12.01" y2="18"></line>
                  </svg>
                  {device.mac} {device.ip !== "" ?`(${device.ip})` : ""}
                </p>
                {#if isAdmin && authkey}
                  <button class="device-authkey" onclick={() => copyAuthkey(authkey)}
                          aria-label={`Copy auth key for ${device.name}`} title="Hover to reveal, click to copy">
                    <span>Auth key:</span>
                    <span class="masked-key" aria-hidden="true">
                      {authkey.slice(0, Math.ceil(authkey.length / 2))}{'*'.repeat(
                        Math.floor(authkey.length / 2)
                      )}
                    </span>
                    <span class="full-key" aria-hidden="true">{authkey}</span>
                  </button>
                {/if}
                <div class="device-wol-actions">
                  <button class="action-button small" aria-label="Wake Device" title="Wake Device" onclick={() => wakeDevice(device.id)}>
                    WAKE UP
                  </button>
                  <button class="action-button small" aria-label="Shutdown Device"
                          disabled={shutdownRequests.includes(device.id)}
                          onclick={() => shutdownDevice(device.id)}>
                    {shutdownRequests.includes(device.id) ? 'SENDING...' : 'SHUTDOWN'}
                  </button>
                </div>
              </div>
            </div>
            <div class="device-actions">
              {#if isAdmin}
                <button
                  class="icon-button move-up-button"
                  aria-label="Move Up"
                  title="Move Up"
                  disabled={devices.indexOf(device) === 0}
                  onclick={() => moveDevice(device.id, 'up')}>
                  <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                    <polyline points="18 15 12 9 6 15"></polyline>
                  </svg>
                </button>
                <button
                  class="icon-button move-down-button"
                  aria-label="Move Down"
                  title="Move Down"
                  disabled={devices.indexOf(device) === devices.length - 1}
                  onclick={() => moveDevice(device.id, 'down')}>
                  <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                    <polyline points="6 9 12 15 18 9"></polyline>
                  </svg>
                </button>
              {/if}
              <button class="icon-button edit-button" aria-label="Edit" title="Edit"
                      onclick={() => goto(`/edit?id=${device.id}`)}>
                <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"></path>
                  <path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"></path>
                </svg>
              </button>
              {#if isAdmin}
                <button class="icon-button delete-button" aria-label="Delete" title="Delete" onclick={() => deleteDevice(device.id)}>
                  <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                    <polyline points="3 6 5 6 21 6"></polyline>
                    <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"></path>
                    <line x1="10" y1="11" x2="10" y2="17"></line>
                    <line x1="14" y1="11" x2="14" y2="17"></line>
                  </svg>
                </button>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style lang="scss">
  .main-content {
    max-width: 1200px;
    margin: 0 auto;
    position: relative;
  }

  /* 헤더 섹션 */
  .header-section {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding-top: 20px;
    margin-bottom: 40px;
    flex-wrap: wrap;
    gap: 20px;
  }

  .title-area {
    flex: 1;
  }

  .main-title {
    font-size: 36px;
    font-weight: bold;
    color: var(--color-black);
    margin: 0 0 8px 0;
  }

  .main-subtitle {
    font-size: 16px;
    color: var(--color-dark-gray);
    margin: 0;
    font-weight: normal;
  }

  .add-button {
    padding: 12px 24px;
    font-size: 15px;
    white-space: nowrap;
  }

  .header-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;

    .icon-button {
      width: 44px;
      height: 44px;
    }
  }


  .icon-button {
    width: 36px;
    height: 36px;
    border-radius: 8px;
    border: 2px solid var(--color-border);
    background: var(--color-light-gray);
    cursor: pointer;
    transition: var(--transition-base);
    display: flex;
    align-items: center;
    justify-content: center;

    &:hover:not(:disabled) {
      background: var(--color-white);
    }

    &:disabled {
      opacity: 0.4;
      cursor: not-allowed;
    }
  }
  
  /* 장치 그리드 */
  .devices-list {
    display: flex;
    flex-direction: column;
    gap: 20px;
    margin-bottom: 40px;
    /* 장치 카드 */
    .device-card {
      background: var(--color-white);
      border-radius: 12px;
      padding: 24px;
      border: 2px solid var(--color-border);
      transition: var(--transition-base);
      display: flex;
      justify-content: space-between;
      align-items: center;
      gap: 16px;
      box-shadow: 0 2px 8px rgba(0, 0, 0, 0.04);
    }

    .device-info {
      display: flex;
      align-items: center;
      gap: 16px;
      flex: 1;
      min-width: 0;
    }

    .device-icon {
      width: 48px;
      height: 48px;
      background: var(--color-light-gray);
      border-radius: 10px;
      display: flex;
      align-items: center;
      justify-content: center;
      flex-shrink: 0;
      border: 2px solid var(--color-border);
      transition: var(--transition-base);

      svg {
        color: var(--color-black);
      }
    }

    .device-details {
      flex: 1;
      min-width: 0;

      .device-name {
        display: flex;
        align-items: center;
        gap: 8px;
        font-size: 18px;
        font-weight: bold;
        color: var(--color-black);
        margin: 0 0 6px 0;
        .connection-status {
          width: 10px;
          height: 10px;
          flex-shrink: 0;
          border-radius: 50%;
          background: #dc2626;

          &.connected {
            background: #16a34a;
          }
        }

        .name-text {
          overflow: hidden;
          text-overflow: ellipsis;
          white-space: nowrap;
        }
      }

      .device-mac {
        font-size: 13px;
        color: var(--color-dark-gray);
        margin: 0;
        font-family: 'Courier New', monospace;
        display: flex;
        align-items: center;
        gap: 6px;

        svg {
          flex-shrink: 0;
        }
      }
      .device-wol-actions {
        display: flex;
        gap: 8px;
        margin-top: 3px;
      }

      .device-authkey {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
        max-width: 100%;
        padding: 6px 0;
        border: 0;
        background: transparent;
        color: var(--color-dark-gray);
        font-family: 'Courier New', monospace;
        font-size: 12px;
        text-align: left;
        cursor: pointer;
        overflow-wrap: anywhere;

        .masked-key, .full-key { min-width: 0; }
        .full-key { display: none; }

        &:hover, &:focus-visible {
          color: var(--color-black);
          .masked-key { display: none; }
          .full-key { display: inline; }
        }
      }
    }

    .device-actions {
      display: flex;
      gap: 8px;
      flex-shrink: 0;
    }

    .move-up-button {
      svg {
        color: var(--color-black);
      }
    }

    .move-down-button {
      svg {
        color: var(--color-black);
      }
    }
  }


  /* 빈 상태 */
  .empty-state {
    text-align: center;
    padding: 80px 20px;

    svg {
      color: var(--color-dark-gray);
      opacity: 0.4;
      margin-bottom: 24px;
    }

    h3 {
      font-size: 22px;
      font-weight: 600;
      color: var(--color-black);
      margin: 0 0 12px 0;
    }

    p {
      font-size: 15px;
      color: var(--color-dark-gray);
      margin: 0;
    }
  }

  /* 반응형 디자인 */
  @media (max-width: 768px) {
    .main-container {
      padding: 0 16px;
    }

    .header-section {
      flex-direction: column;
      align-items: stretch;
      gap: 16px;
    }

    .title-area {
      text-align: center;
    }

    .main-title {
      font-size: 28px;
    }

    .main-subtitle {
      font-size: 14px;
    }

    .add-button {
      flex: 1 1 auto;
    }

    .devices-list {
      gap: 16px;

      .device-details {
        .device-authkey {
          display: none;
        }

        .device-wol-actions {
          display: grid;
          grid-template-columns: repeat(2, minmax(0, 1fr));
        }
      }

      .device-actions {
        display: grid;
        grid-template-columns: repeat(2, 36px);
      }
    }

    .device-card {
      padding: 20px;
    }
  }
</style>
