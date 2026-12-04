import { useState, useEffect, useCallback, useRef } from 'react';
import { listen } from '@tauri-apps/api/event';
import { healthApi, binanceApi, isTauriDesktop } from '../services/api';
import { playNewTradeSound, playCompletedTradeSound } from '../utils/audioAlerts';

const PREF_STORAGE_KEYS = {
  syncIntervalSeconds: 'binance_sync_interval_seconds',
  soundEnabled: 'p2p_sound_alerts_enabled',
  soundNewOrderEnabled: 'p2p_sound_new_order_enabled',
  soundCompletedOrderEnabled: 'p2p_sound_completed_order_enabled',
  toastsEnabled: 'p2p_toasts_enabled',
  appTheme: 'p2p_app_theme',
  timeFormat: 'p2p_time_format',
  timeShowSeconds: 'p2p_time_show_seconds',
};

function loadInitialPreferences() {
  const savedInterval = localStorage.getItem(PREF_STORAGE_KEYS.syncIntervalSeconds);
  return {
    syncIntervalSeconds: savedInterval !== null ? parseInt(savedInterval, 10) : 15,
    soundEnabled: localStorage.getItem(PREF_STORAGE_KEYS.soundEnabled) !== 'false',
    soundNewOrderEnabled: localStorage.getItem(PREF_STORAGE_KEYS.soundNewOrderEnabled) !== 'false',
    soundCompletedOrderEnabled: localStorage.getItem(PREF_STORAGE_KEYS.soundCompletedOrderEnabled) !== 'false',
    toastsEnabled: localStorage.getItem(PREF_STORAGE_KEYS.toastsEnabled) !== 'false',
    appTheme: localStorage.getItem(PREF_STORAGE_KEYS.appTheme) || 'DEEP_SLATE',
    timeFormat: localStorage.getItem(PREF_STORAGE_KEYS.timeFormat) === '12H' ? '12H' : '24H',
    timeShowSeconds: localStorage.getItem(PREF_STORAGE_KEYS.timeShowSeconds) === 'true',
  };
}

export function useAppLifecycle() {
  const [health, setHealth] = useState(() => {
    const cachedConfigured = localStorage.getItem('p2p_binance_api_configured') === 'true';
    const cachedOrders = Number(localStorage.getItem('p2p_stored_binance_orders') || 0);
    const cachedLastSync = localStorage.getItem('p2p_last_synced_at');
    return {
      status: 'checking',
      binance_api_configured: cachedConfigured,
      masked_api_key: '',
      stored_binance_orders: cachedOrders,
      last_synced_at: cachedLastSync,
    };
  });

  const [refreshTrigger, setRefreshTrigger] = useState(0);
  const [isSyncingBg, setIsSyncingBg] = useState(false);
  const [syncError, setSyncError] = useState(null);
  const [syncToast, setSyncToast] = useState(null);
  const [hasActiveTrades, setHasActiveTrades] = useState(false);
  const [preferences, setPreferences] = useState(loadInitialPreferences);

  const updatePreference = useCallback((key, value) => {
    setPreferences((prev) => ({ ...prev, [key]: value }));
    const storageKey = PREF_STORAGE_KEYS[key];
    if (storageKey) {
      localStorage.setItem(storageKey, String(value));
    }
  }, []);

  const { syncIntervalSeconds, appTheme } = preferences;

  const prevInProgressCountRef = useRef(0);
  const prevTotalOrdersRef = useRef(null);
  const initialAutoSyncDone = useRef(false);
  const isSyncingRef = useRef(false);
  const lastSyncFinishedAtRef = useRef(0);
  const lastReconcileAtRef = useRef(0);
  const toastTimeoutRef = useRef(null);

  const showToast = useCallback((msg) => {
    const isToastsActive = localStorage.getItem('p2p_toasts_enabled') !== 'false';
    if (!isToastsActive) return;
    if (toastTimeoutRef.current) clearTimeout(toastTimeoutRef.current);
    setSyncToast(msg);
    toastTimeoutRef.current = setTimeout(() => {
      setSyncToast(null);
    }, 4000);
  }, []);

  const checkHealth = useCallback(async () => {
    try {
      const data = await healthApi.check();
      setHealth(data);

      if (data?.binance_api_configured !== undefined) {
        localStorage.setItem('p2p_binance_api_configured', String(Boolean(data.binance_api_configured)));
      }
      if (data?.stored_binance_orders !== undefined) {
        localStorage.setItem('p2p_stored_binance_orders', String(data.stored_binance_orders));
      }
      if (data?.last_synced_at) {
        localStorage.setItem('p2p_last_synced_at', String(data.last_synced_at));
      }

      const inProgress = data?.stored_in_progress_orders || 0;
      const totalStored = data?.stored_binance_orders || 0;

      // Alerta sonora para órdenes entrantes
      if (inProgress > prevInProgressCountRef.current) {
        playNewTradeSound();
      } else if (
        prevTotalOrdersRef.current !== null &&
        (totalStored > prevTotalOrdersRef.current || (prevInProgressCountRef.current > 0 && inProgress === 0))
      ) {
        playCompletedTradeSound();
      }

      prevInProgressCountRef.current = inProgress;
      prevTotalOrdersRef.current = totalStored;
      setHasActiveTrades(inProgress > 0);
      return data;
    } catch {
      setHealth((prev) => ({ ...prev, status: 'offline' }));
      return null;
    }
  }, []);

  const runIncrementalSync = useCallback(
    async (silent = false, { fastMode = false } = {}) => {
      if (isSyncingRef.current) return;
      isSyncingRef.current = true;
      setIsSyncingBg(true);
      try {
        const data = await binanceApi.syncOrders({
          force_full_90d: false,
          fast_mode: Boolean(fastMode),
        });
        if (!fastMode) {
          lastReconcileAtRef.current = Date.now();
        }
        setSyncError(null);
        // Si hay órdenes nuevas, cambios reales de estado/monto o trades activos, refrescamos vistas
        if (data.new_orders > 0 || data.updated_orders > 0 || data.has_in_progress) {
          setRefreshTrigger((prev) => prev + 1);
        }
        setHasActiveTrades(Boolean(data.has_in_progress));
        await checkHealth();
        if (!silent || data.new_orders > 0) {
          showToast(
            data.new_orders > 0
              ? `+${data.new_orders} nuevas órdenes sincronizadas`
              : 'Al día con Binance P2P'
          );
        }
      } catch (err) {
        console.error('Error en sincronización incremental:', err);
        setSyncError(err.message || 'Error de conexión');
      } finally {
        isSyncingRef.current = false;
        lastSyncFinishedAtRef.current = Date.now();
        setIsSyncingBg(false);
      }
    },
    [checkHealth, showToast]
  );

  // Auto-sync inicial (solo web dev; en Tauri Desktop el Poller en Rust arranca automáticamente)
  useEffect(() => {
    checkHealth().then((data) => {
      if (data?.binance_api_configured && !initialAutoSyncDone.current) {
        initialAutoSyncDone.current = true;
        if (isTauriDesktop()) {
          binanceApi.triggerPollerWake({ force_reconcile: true, respect_cooldown: false }).catch(() => {});
        } else {
          runIncrementalSync(true, { fastMode: false });
        }
      }
    });
  }, [checkHealth, runIncrementalSync]);

  // Sincronizar intervalo configurado con el Poller de Rust en Tauri Desktop
  useEffect(() => {
    if (!isTauriDesktop()) return;
    binanceApi
      .setPollerConfig({
        interval_seconds: Number(syncIntervalSeconds) || 0,
        window_visible: typeof document === 'undefined' ? true : !document.hidden,
      })
      .catch(() => {});
  }, [syncIntervalSeconds]);

  // Suscripción a eventos push del Poller de Rust (binance:sync-status y binance:orders-changed)
  useEffect(() => {
    if (!isTauriDesktop()) return;

    let active = true;
    const unlisteners = [];

    Promise.all([
      listen('binance:sync-status', (event) => {
        if (!active) return;
        const p = event?.payload || {};
        setIsSyncingBg(Boolean(p.syncing));
        if (p.error) {
          setSyncError(p.error);
        } else if (p.syncing === false) {
          setSyncError(null);
        }
        if (p.last_synced_at) {
          setHealth((prev) => ({ ...prev, last_synced_at: p.last_synced_at }));
          localStorage.setItem('p2p_last_synced_at', String(p.last_synced_at));
        }
      }),
      listen('binance:orders-changed', (event) => {
        if (!active) return;
        const p = event?.payload || {};
        setHasActiveTrades(Boolean(p.has_in_progress));
        setRefreshTrigger((prev) => prev + 1);
        checkHealth();
        if (p.new_orders > 0) {
          showToast(`+${p.new_orders} nuevas órdenes sincronizadas`);
        }
      }),
    ])
      .then((fns) => {
        if (!active) {
          fns.forEach((fn) => fn());
        } else {
          unlisteners.push(...fns);
        }
      })
      .catch(() => {});

    return () => {
      active = false;
      unlisteners.forEach((fn) => fn());
    };
  }, [checkHealth, showToast]);

  // Polling JS solo como fallback en modo web dev (en Tauri Desktop lo ejecuta el hilo Rust)
  useEffect(() => {
    if (isTauriDesktop()) return;
    if (!health.binance_api_configured || !syncIntervalSeconds || syncIntervalSeconds <= 0) return;
    const effectiveIntervalSeconds = hasActiveTrades ? Math.min(5, syncIntervalSeconds) : syncIntervalSeconds;
    const RECONCILE_INTERVAL_MS = 5 * 60 * 1000;

    const interval = setInterval(() => {
      if (typeof document !== 'undefined' && document.hidden) return;
      const needsReconcile = Date.now() - lastReconcileAtRef.current >= RECONCILE_INTERVAL_MS;
      runIncrementalSync(true, { fastMode: !needsReconcile });
    }, effectiveIntervalSeconds * 1000);
    return () => clearInterval(interval);
  }, [health.binance_api_configured, syncIntervalSeconds, hasActiveTrades, runIncrementalSync]);

  // Refresco instantáneo al volver a enfocar la ventana (ej. Alt+Tab desde Binance)
  useEffect(() => {
    if (!health.binance_api_configured) return;
    if (typeof window === 'undefined' || typeof document === 'undefined') return;

    const triggerFocusSync = () => {
      if (document.hidden) return;
      if (isTauriDesktop()) {
        binanceApi.setPollerConfig({ window_visible: true }).catch(() => {});
        binanceApi.triggerPollerWake({ force_reconcile: false, respect_cooldown: true }).catch(() => {});
        return;
      }
      if (isSyncingRef.current) return;
      if (Date.now() - lastSyncFinishedAtRef.current < 3000) return;
      runIncrementalSync(true, { fastMode: true });
    };

    const handleVisibilityChange = () => {
      if (isTauriDesktop()) {
        binanceApi.setPollerConfig({ window_visible: !document.hidden }).catch(() => {});
      }
      if (!document.hidden) triggerFocusSync();
    };

    window.addEventListener('focus', triggerFocusSync);
    document.addEventListener('visibilitychange', handleVisibilityChange);
    return () => {
      window.removeEventListener('focus', triggerFocusSync);
      document.removeEventListener('visibilitychange', handleVisibilityChange);
    };
  }, [health.binance_api_configured, runIncrementalSync]);

  // Sincronización de tema en el DOM
  useEffect(() => {
    if (typeof document !== 'undefined') {
      document.documentElement.setAttribute('data-theme', appTheme);
      document.body.setAttribute('data-theme', appTheme);
    }
  }, [appTheme]);

  // Limpieza de timeouts pendientes al desmontar el ciclo de vida de la app
  useEffect(() => {
    return () => {
      if (toastTimeoutRef.current) {
        clearTimeout(toastTimeoutRef.current);
      }
    };
  }, []);

  return {
    health,
    checkHealth,
    refreshTrigger,
    setRefreshTrigger,
    isSyncingBg,
    syncError,
    syncToast,
    showToast,
    runIncrementalSync,
    preferences,
    updatePreference,
  };
}
