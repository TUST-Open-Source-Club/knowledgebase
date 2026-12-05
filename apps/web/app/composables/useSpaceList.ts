import { spaceApi } from '@infrastructure/http/api';
import type { Space } from '~/types/api';

/** 侧边栏与工作台共享的空间列表，创建/重命名/删除后统一刷新。 */
export function useSpaceList() {
  const auth = useAuthStore();
  const spaces = useState<Space[]>('space-list', () => []);
  const loaded = useState<boolean>('space-list-loaded', () => false);
  const loading = useState<boolean>('space-list-loading', () => false);

  async function refresh() {
    if (!auth.isAuthenticated) {
      spaces.value = [];
      loaded.value = true;
      return;
    }
    loading.value = true;
    try {
      spaces.value = (await spaceApi.list(1, 50)).items;
      loaded.value = true;
    } catch {
      spaces.value = [];
    } finally {
      loading.value = false;
    }
  }

  return { spaces, loaded, loading, refresh };
}
