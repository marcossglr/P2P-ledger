import { useState, useEffect, useCallback } from 'react';
import { listen } from '@tauri-apps/api/event';
import { binanceApi } from '../services/api';

/**
 * Hook compartido para gestionar credenciales Binance P2P y sincronización con barra de progreso.
 * Consumido por BinanceApiModal y BinancePrivateApiSection.
 */
export function useBinanceSyncForm({
  apiConfigured = false,
  enabled = true,
  onSyncComplete,
  onMessage,
  onError,
} = {}) {
  const [apiKey, setApiKey] = useState('');
  const [apiSecret, setApiSecret] = useState('');
  const [showKeyForm, setShowKeyForm] = useState(!apiConfigured);
  const [loading, setLoading] = useState(false);
  const [syncProgress, setSyncProgress] = useState(null);

  const hasNewKeys = Boolean(apiKey.trim() && apiSecret.trim());

  useEffect(() => {
    if (!enabled) return undefined;
    let unlistenFn = null;
    let isMounted = true;

    async function setupListener() {
      try {
        unlistenFn = await listen('binance-sync-progress', (event) => {
          if (!isMounted || !event?.payload) return;
          setSyncProgress(event.payload);
          if (event.payload.stage === 'ERROR' && onError) {
            onError(event.payload.message || 'Error durante la sincronización');
          }
        });
      } catch {
        // En entorno de test/web no Tauri
      }
    }

    setupListener();
    return () => {
      isMounted = false;
      if (unlistenFn) unlistenFn();
    };
  }, [enabled, onError]);

  const handlePasteKey = useCallback(async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (text) {
        setApiKey(text.replace(/[\r\n\t\s]/g, ''));
      }
    } catch {
      // Ignorar restricciones de portapapeles
    }
  }, []);

  const handleConnectAndSync = useCallback(
    async (e, forceFull = false) => {
      if (e?.preventDefault) e.preventDefault();
      if (onError) onError(null);
      if (onMessage) onMessage(null);

      const shouldDoFull180d = forceFull || hasNewKeys;
      if (shouldDoFull180d) {
        const confirmed = window.confirm(
          'Se descargará el historial completo de los últimos 180 días desde Binance. ' +
            'Puede tardar unos momentos y realiza consultas a la API. ¿Deseas continuar?'
        );
        if (!confirmed) return;
      }

      setLoading(true);
      setSyncProgress({
        stage: 'VALIDATING',
        current_window: 0,
        total_windows: 1,
        percent: 5,
        orders_found: 0,
        message: 'Verificando acceso de Comerciante P2P en Binance...',
      });

      try {
        const payload = shouldDoFull180d ? { force_full_180d: true, days: 180 } : {};
        if (hasNewKeys) {
          payload.api_key = apiKey.trim();
          payload.api_secret = apiSecret.trim();
        }

        const data = await binanceApi.syncOrders(payload);

        setApiKey('');
        setApiSecret('');
        setShowKeyForm(false);
        setSyncProgress({
          stage: 'DONE',
          current_window: 1,
          total_windows: 1,
          percent: 100,
          orders_found: data.fetched_count || 0,
          message: `Sincronización finalizada: ${data.fetched_count || 0} órdenes procesadas (${data.new_orders || 0} nuevas).`,
        });

        if (onMessage) {
          onMessage(
            `Sincronización ${data.sync_mode === 'INCREMENTAL' ? 'incremental' : 'completa de 180 días'} completada: ${data.fetched_count || 0} órdenes verificadas (${data.new_orders || 0} nuevas).`
          );
        }
        if (onSyncComplete) onSyncComplete();
      } catch (err) {
        if (onError) onError(err?.message || 'Error al conectar con Binance API');
      } finally {
        setLoading(false);
      }
    },
    [apiKey, apiSecret, hasNewKeys, onError, onMessage, onSyncComplete]
  );

  const handleDisconnectApi = useCallback(async () => {
    if (!window.confirm('¿Desvincular llaves de Binance? El historial guardado no se borrará.')) {
      return;
    }
    if (onError) onError(null);
    if (onMessage) onMessage(null);
    setLoading(true);
    try {
      await binanceApi.deleteConfig();
      if (onMessage) onMessage('Credenciales desvinculadas correctamente.');
      setShowKeyForm(true);
      if (onSyncComplete) onSyncComplete();
    } catch (err) {
      if (onError) onError(err?.message || 'Error al desvincular credenciales');
    } finally {
      setLoading(false);
    }
  }, [onError, onMessage, onSyncComplete]);

  return {
    apiKey,
    setApiKey,
    apiSecret,
    setApiSecret,
    showKeyForm,
    setShowKeyForm,
    loading,
    setLoading,
    syncProgress,
    hasNewKeys,
    handlePasteKey,
    handleConnectAndSync,
    handleDisconnectApi,
  };
}
