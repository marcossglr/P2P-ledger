import { useState, useEffect, useCallback, useRef } from 'react';
import { operationsApi, binanceApi, bankInventoryApi } from '../services/api';

const CACHE_KEY_PREFIX = 'p2p_cache_dashboard_';

function getCachedDashboard(asset, fiat) {
  try {
    const raw = localStorage.getItem(`${CACHE_KEY_PREFIX}${asset}_${fiat}`);
    if (!raw) return null;
    const parsed = JSON.parse(raw);
    // Válido si fue guardado hace menos de 24 horas
    if (parsed && parsed.timestamp && Date.now() - parsed.timestamp < 24 * 60 * 60 * 1000) {
      return parsed.data;
    }
  } catch {
    // Si falla el parseo, ignorar
  }
  return null;
}

function setCachedDashboard(asset, fiat, data) {
  try {
    localStorage.setItem(
      `${CACHE_KEY_PREFIX}${asset}_${fiat}`,
      JSON.stringify({ timestamp: Date.now(), data })
    );
  } catch {
    // Manejo de quota
  }
}

/**
 * Hook para cargar, actualizar y gestionar el estado del dashboard de operaciones del día
 * con estrategia Stale-While-Revalidate para renderizado inicial instantáneo (0ms).
 */
export function useOperationsDashboard({
  isActive = true,
  selectedAsset = 'USDT',
  fiatCurrency = 'VES',
  refreshTrigger,
  onPairsDetected,
}) {
  const [data, setData] = useState(() => getCachedDashboard(selectedAsset, fiatCurrency));
  const [loading, setLoading] = useState(() => !getCachedDashboard(selectedAsset, fiatCurrency));
  const [refreshing, setRefreshing] = useState(false);
  const [error, setError] = useState(null);
  const [bankFeePct, setBankFeePct] = useState(0.3);

  const hasDataRef = useRef(Boolean(data));
  const isMountedRef = useRef(true);
  const isDirtyRef = useRef(false);
  const onPairsDetectedRef = useRef(onPairsDetected);
  onPairsDetectedRef.current = onPairsDetected;

  useEffect(() => {
    isMountedRef.current = true;
    return () => {
      isMountedRef.current = false;
    };
  }, []);

  const fetchTodayDashboard = useCallback(
    async (options = {}) => {
      // Protegerse si se pasa directamente a un onClick y recibe el SyntheticEvent
      const isInitial = typeof options === 'boolean' ? options : Boolean(options?.isInitial);

      if (!hasDataRef.current || isInitial) {
        if (isMountedRef.current) setLoading(true);
      } else {
        if (isMountedRef.current) setRefreshing(true);
      }

      try {
        const queryParams = {
          only_today: true,
          bank_fee_pct: bankFeePct || 0,
        };
        if (selectedAsset !== 'ALL') queryParams.asset = selectedAsset;
        if (fiatCurrency !== 'ALL') queryParams.fiat_currency = fiatCurrency;

        const [json, myAdsResult, bankInvResult, fundingWalletResult] = await Promise.allSettled([
          operationsApi.getOperations(queryParams),
          binanceApi.getMyAds(),
          bankInventoryApi.getInventory(),
          binanceApi.getFundingWallet(),
        ]);

        const opsData = json.status === 'fulfilled' ? json.value : {};
        const myAds = myAdsResult.status === 'fulfilled' ? (myAdsResult.value || []) : [];
        const bankInventory = bankInvResult.status === 'fulfilled' ? bankInvResult.value : null;
        const fundingWallet = fundingWalletResult.status === 'fulfilled' ? fundingWalletResult.value : null;

        const mergedData = {
          ...opsData,
          my_ads: myAds,
          bank_inventory: bankInventory,
          funding_wallet: fundingWallet,
        };

        if (isMountedRef.current) {
          setData(mergedData);
          setError(null);
          hasDataRef.current = true;
          setCachedDashboard(selectedAsset, fiatCurrency, mergedData);
        }

        if (mergedData?.available_assets && onPairsDetectedRef.current) {
          onPairsDetectedRef.current(mergedData.available_assets, mergedData.available_fiats || ['VES']);
        }
      } catch (err) {
        console.error('Error cargando operaciones de hoy:', err);
        if (isMountedRef.current) {
          setError(err?.message || 'Error cargando operaciones');
        }
      } finally {
        if (isMountedRef.current) {
          setLoading(false);
          setRefreshing(false);
        }
      }
    },
    [selectedAsset, fiatCurrency, bankFeePct]
  );

  useEffect(() => {
    if (!isActive) {
      isDirtyRef.current = true;
      return;
    }
    fetchTodayDashboard({ isInitial: isDirtyRef.current && !hasDataRef.current });
    isDirtyRef.current = false;
  }, [fetchTodayDashboard, refreshTrigger, isActive]);

  // Sincronizar automáticamente la tasa de comisión configurada en los ajustes de bancos sin disparar bucles
  useEffect(() => {
    const acc =
      data?.bank_inventory?.accounts?.find((a) => a.is_default) ||
      data?.bank_inventory?.accounts?.[0];
    if (acc?.pago_movil_fee_pct != null) {
      const parsedFee = Number(acc.pago_movil_fee_pct);
      setBankFeePct((prev) => (prev !== parsedFee ? parsedFee : prev));
    }
  }, [data?.bank_inventory?.accounts]);

  const handleSeedDemo = useCallback(async () => {
    try {
      await operationsApi.seedDemo();
      await fetchTodayDashboard(true);
    } catch (err) {
      console.error('Error al poblar demo:', err);
    }
  }, [fetchTodayDashboard]);

  const handleClearDemo = useCallback(async () => {
    try {
      await operationsApi.clearOperations(true);
      await fetchTodayDashboard(true);
    } catch (err) {
      console.error('Error al limpiar demo:', err);
    }
  }, [fetchTodayDashboard]);

  const updateBankInventory = useCallback((updatedInv) => {
    setData((prev) => (prev ? { ...prev, bank_inventory: updatedInv } : prev));
  }, []);

  return {
    data,
    loading,
    refreshing,
    error,
    bankFeePct,
    setBankFeePct,
    fetchTodayDashboard,
    handleSeedDemo,
    handleClearDemo,
    updateBankInventory,
  };
}
