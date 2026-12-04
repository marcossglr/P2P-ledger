import { useState, useEffect, useCallback, useMemo, useRef } from 'react';
import { listen } from '@tauri-apps/api/event';
import { binanceApi, isTauriDesktop } from '../services/api';

/**
 * Hook dedicado para gestionar "Mis Anuncios" de Binance P2P en modo solo lectura y analítica:
 * - Carga instantánea (0ms) desde SQLite (binance_ads + cruce con binance_orders).
 * - Sincronización en vivo desde Binance Merchant API (listWithPagination).
 * - Filtros de estado, tipo y búsqueda.
 * - Cálculo de KPIs consolidados (liquidez activa, spread propio, rendimiento vinculado).
 */
export function useMyAds({
  isActive = true,
  isAdsTabActive = false,
  apiConfigured = false,
  selectedAsset = 'USDT',
  fiatCurrency = 'VES',
  refreshTrigger = 0,
}) {
  const [ads, setAds] = useState([]);
  const [loading, setLoading] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [error, setError] = useState(null);
  const [lastSyncedAt, setLastSyncedAt] = useState(null);

  // Filtros de la vista de anuncios
  const [statusFilter, setStatusFilter] = useState('ALL'); // ALL | ACTIVO | PAUSADO
  const [sideFilter, setSideFilter] = useState('ALL'); // ALL | COMPRA | VENTA
  const [searchQuery, setSearchQuery] = useState('');

  const isMountedRef = useRef(true);
  const hasLoadedRef = useRef(false);
  const isSyncingRef = useRef(false);
  const lastSyncFinishedAtRef = useRef(0);

  useEffect(() => {
    isMountedRef.current = true;
    return () => {
      isMountedRef.current = false;
    };
  }, []);

  const loadStoredAds = useCallback(async () => {
    try {
      const stored = await binanceApi.getStoredMyAds();
      if (isMountedRef.current && Array.isArray(stored)) {
        const openAds = stored.filter((ad) => ad.status_label !== 'CERRADO');
        setAds(openAds);
        if (openAds.length > 0) {
          hasLoadedRef.current = true;
          const latest = openAds[0]?.updated_at;
          if (latest) setLastSyncedAt(latest);
        }
      }
    } catch {
      // Fallback silencioso si todavía no hay anuncios guardados
    }
  }, []);

  const syncLiveAds = useCallback(async ({ silent = false } = {}) => {
    if (isSyncingRef.current) return;
    isSyncingRef.current = true;

    if (isMountedRef.current) {
      if (!hasLoadedRef.current && !silent) {
        setLoading(true);
      } else {
        setRefreshing(true);
      }
    }

    try {
      const liveAds = await binanceApi.getMyAds();
      if (isMountedRef.current) {
        const openAds = Array.isArray(liveAds)
          ? liveAds.filter((ad) => ad.status_label !== 'CERRADO')
          : [];
        setAds(openAds);
        setError(null);
        hasLoadedRef.current = true;
        setLastSyncedAt(new Date().toISOString());
      }
    } catch (err) {
      if (isMountedRef.current) {
        setError(err?.message || String(err) || 'Error consultando anuncios en Binance');
      }
    } finally {
      isSyncingRef.current = false;
      lastSyncFinishedAtRef.current = Date.now();
      if (isMountedRef.current) {
        setLoading(false);
        setRefreshing(false);
      }
    }
  }, []);

  // Carga inicial (SQLite inmediato 0ms) + refresco en vivo solo si no usamos eventos push o en web dev
  useEffect(() => {
    if (!isActive) return;
    loadStoredAds().then(() => {
      if (apiConfigured && (!isTauriDesktop() || !hasLoadedRef.current)) {
        syncLiveAds({ silent: true });
      }
    });
  }, [isActive, apiConfigured, refreshTrigger, loadStoredAds, syncLiveAds]);

  // En Tauri Desktop: avisar al Poller de Rust cuando la pestaña "Mis Anuncios" está visible
  // y recibir actualizaciones push directas (binance:ads-changed) solo cuando hay cambios reales
  useEffect(() => {
    if (!isTauriDesktop()) return;
    const adsVisible = Boolean(isActive && isAdsTabActive && apiConfigured);
    binanceApi.setPollerConfig({ ads_tab_active: adsVisible }).catch(() => {});

    return () => {
      if (adsVisible) {
        binanceApi.setPollerConfig({ ads_tab_active: false }).catch(() => {});
      }
    };
  }, [isActive, isAdsTabActive, apiConfigured]);

  useEffect(() => {
    if (!isTauriDesktop() || !isActive) return;

    let active = true;
    let unlisten = null;

    listen('binance:ads-changed', (event) => {
      if (!active || !isMountedRef.current) return;
      const payload = event?.payload;
      if (Array.isArray(payload?.ads)) {
        const openAds = payload.ads.filter((ad) => ad.status_label !== 'CERRADO');
        setAds(openAds);
        setError(null);
        hasLoadedRef.current = true;
        if (payload.synced_at) {
          setLastSyncedAt(payload.synced_at);
        }
      }
    })
      .then((fn) => {
        if (!active) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {});

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [isActive]);

  // Fallback de polling JS solo en modo web dev (en Tauri Desktop lo gestiona el Poller en Rust)
  useEffect(() => {
    if (isTauriDesktop()) return;
    if (!isActive || !isAdsTabActive || !apiConfigured) return;

    const timer = setInterval(() => {
      if (typeof document === 'undefined' || !document.hidden) {
        syncLiveAds({ silent: true });
      }
    }, 12000);

    const triggerFocusSync = () => {
      if (typeof document !== 'undefined' && document.hidden) return;
      if (isSyncingRef.current) return;
      if (Date.now() - lastSyncFinishedAtRef.current < 3000) return;
      syncLiveAds({ silent: true });
    };

    const handleVisibilityChange = () => {
      if (typeof document !== 'undefined' && !document.hidden) {
        triggerFocusSync();
      }
    };

    if (typeof window !== 'undefined') {
      window.addEventListener('focus', triggerFocusSync);
    }
    if (typeof document !== 'undefined') {
      document.addEventListener('visibilitychange', handleVisibilityChange);
    }

    return () => {
      clearInterval(timer);
      if (typeof window !== 'undefined') {
        window.removeEventListener('focus', triggerFocusSync);
      }
      if (typeof document !== 'undefined') {
        document.removeEventListener('visibilitychange', handleVisibilityChange);
      }
    };
  }, [isActive, isAdsTabActive, apiConfigured, syncLiveAds]);

  // Filtrado de anuncios
  const filteredAds = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return ads.filter((ad) => {
      if (statusFilter !== 'ALL' && ad.status_label !== statusFilter) return false;
      if (sideFilter !== 'ALL' && ad.adv_type !== sideFilter) return false;
      if (q) {
        const haystack = [
          ad.adv_no,
          ad.asset,
          ad.fiat_unit,
          ad.adv_type,
          ad.status_label,
          ...(ad.trade_methods || []),
        ]
          .join(' ')
          .toLowerCase();
        if (!haystack.includes(q)) return false;
      }
      return true;
    });
  }, [ads, statusFilter, sideFilter, searchQuery]);

  // KPIs consolidados de los anuncios
  const summary = useMemo(() => {
    let activeCount = 0;
    let pausedCount = 0;
    let activeBuyCount = 0;
    let activeSellCount = 0;
    let activeBuyLiquidity = 0;
    let activeSellLiquidity = 0;
    let totalOrders = 0;
    let todayOrders = 0;
    let inProgressOrders = 0;
    let totalCryptoVolume = 0;

    const targetAsset = String(selectedAsset || 'USDT').toUpperCase();
    const targetFiat = String(fiatCurrency || 'VES').toUpperCase();
    let bestOwnSellPrice = null; // Menor precio al que vendo (más competitivo)
    let bestOwnBuyPrice = null; // Mayor precio al que compro (más competitivo)

    for (const ad of ads) {
      if (ad.status_label === 'ACTIVO') {
        activeCount += 1;
        if (ad.adv_type === 'COMPRA') {
          activeBuyCount += 1;
          activeBuyLiquidity += Number(ad.surplus_amount || 0);
        } else {
          activeSellCount += 1;
          activeSellLiquidity += Number(ad.surplus_amount || 0);
        }

        const samePair =
          String(ad.asset || '').toUpperCase() === targetAsset &&
          String(ad.fiat_unit || '').toUpperCase() === targetFiat;
        const p = Number(ad.price || 0);
        if (samePair && p > 0) {
          if (ad.adv_type === 'VENTA') {
            if (bestOwnSellPrice == null || p < bestOwnSellPrice) bestOwnSellPrice = p;
          } else if (ad.adv_type === 'COMPRA') {
            if (bestOwnBuyPrice == null || p > bestOwnBuyPrice) bestOwnBuyPrice = p;
          }
        }
      } else if (ad.status_label === 'PAUSADO') {
        pausedCount += 1;
      }

      const st = ad.stats || {};
      totalOrders += Number(st.total_orders || 0);
      todayOrders += Number(st.today_orders || 0);
      inProgressOrders += Number(st.in_progress_orders || 0);
      totalCryptoVolume += Number(st.total_crypto_volume || 0);
    }

    let ownSpreadAbs = null;
    let ownSpreadPct = null;
    if (bestOwnSellPrice != null && bestOwnBuyPrice != null && bestOwnBuyPrice > 0) {
      ownSpreadAbs = bestOwnSellPrice - bestOwnBuyPrice;
      ownSpreadPct = (ownSpreadAbs / bestOwnBuyPrice) * 100;
    }

    return {
      totalCount: ads.length,
      activeCount,
      pausedCount,
      activeBuyCount,
      activeSellCount,
      activeBuyLiquidity,
      activeSellLiquidity,
      totalOrders,
      todayOrders,
      inProgressOrders,
      totalCryptoVolume,
      bestOwnSellPrice,
      bestOwnBuyPrice,
      ownSpreadAbs,
      ownSpreadPct,
    };
  }, [ads, selectedAsset, fiatCurrency]);

  return {
    ads,
    filteredAds,
    summary,
    loading,
    refreshing,
    error,
    lastSyncedAt,
    statusFilter,
    setStatusFilter,
    sideFilter,
    setSideFilter,
    searchQuery,
    setSearchQuery,
    refreshAds: () => syncLiveAds({ silent: false }),
  };
}
