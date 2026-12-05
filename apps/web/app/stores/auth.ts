import { computed, ref } from 'vue';
import { defineStore } from 'pinia';
import { authApi, usersApi } from '@infrastructure/http/api';
import { ApiError, clearTokens, getAccessToken, setTokens } from '@infrastructure/http/client';
import type { AuthResponse, User } from '~/types/api';

export const useAuthStore = defineStore('auth', () => {
  const user = ref<User | null>(null);
  const initialized = ref(false);
  const busy = ref(false);
  const isAuthenticated = computed(() => Boolean(user.value && getAccessToken()));

  function applyAuth(response: AuthResponse): void {
    setTokens(response);
    user.value = response.user;
  }

  async function init(): Promise<void> {
    if (initialized.value) return;
    initialized.value = true;
    if (!getAccessToken()) return;
    try {
      user.value = await authApi.me();
    } catch {
      clearTokens();
      user.value = null;
    }
  }

  async function login(
    email: string,
    password: string
  ): Promise<{ twoFactorRequired: boolean; challengeId?: string }> {
    busy.value = true;
    try {
      const response = await authApi.login({ email, password });
      applyAuth(response);
      return { twoFactorRequired: false };
    } catch (error) {
      if (error instanceof ApiError && error.code === 'TWO_FACTOR_REQUIRED') {
        return {
          twoFactorRequired: true,
          challengeId: String(error.details?.challenge_id ?? ''),
        };
      }
      throw error;
    } finally {
      busy.value = false;
    }
  }

  async function login2fa(challengeId: string, code: string): Promise<void> {
    busy.value = true;
    try {
      applyAuth(await authApi.login2fa({ challenge_id: challengeId, code }));
    } finally {
      busy.value = false;
    }
  }

  async function register(email: string, password: string, name: string): Promise<void> {
    busy.value = true;
    try {
      applyAuth(await authApi.register({ email, password, name }));
    } finally {
      busy.value = false;
    }
  }

  async function logout(): Promise<void> {
    try {
      await authApi.logout();
    } catch {
      // 本地状态无论如何都要清理。
    } finally {
      clearTokens();
      user.value = null;
    }
  }

  async function refreshMe(): Promise<void> {
    if (!getAccessToken()) return;
    user.value = await authApi.me();
  }

  async function updateProfile(input: { name?: string; avatar_url?: string }): Promise<void> {
    user.value = await usersApi.updateMe(input);
  }

  return {
    user,
    initialized,
    busy,
    isAuthenticated,
    init,
    login,
    login2fa,
    register,
    logout,
    refreshMe,
    updateProfile,
  };
});
