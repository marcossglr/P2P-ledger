import { useState, useEffect, useCallback, useRef } from 'react';
import { operationsApi } from '../services/api';

/**
 * Hook global que mantiene sincronizadas todas las órdenes EN PROCESO (IN_PROGRESS)
 * del workspace activo, independientemente de la vista o los filtros de fecha del Libro.
 */
export function useActiveOrders({
  refreshTrigger = 0,
  activeWorkspaceId = 'default',
  inProgressHint = 0,
}) {
  const [activeOrders, setActiveOrders] = useState([]);
  const [loading, setLoading] = useState(false);
  const isMountedRef = useRef(true);
  const lastWorkspaceRef = useRef(activeWorkspaceId);

  useEffect(() => {
    isMountedRef.current = true;
    return () => {
      isMountedRef.current = false;
    };
  }, []);

  const fetchActiveOrders = useCallback(async () => {
    try {
      if (isMountedRef.current) setLoading(true);
      const list = await operationsApi.getInProgressOrders();
      if (isMountedRef.current) {
        setActiveOrders(Array.isArray(list) ? list : []);
      }
    } catch (err) {
      console.error('Error cargando órdenes en proceso:', err);
    } finally {
      if (isMountedRef.current) setLoading(false);
    }
  }, []);

  // Limpiar inmediatamente al cambiar de workspace
  useEffect(() => {
    if (lastWorkspaceRef.current !== activeWorkspaceId) {
      lastWorkspaceRef.current = activeWorkspaceId;
      setActiveOrders([]);
    }
  }, [activeWorkspaceId]);

  // Refrescar cuando cambie refreshTrigger, workspace o el conteo reportado por health
  useEffect(() => {
    fetchActiveOrders();
  }, [fetchActiveOrders, refreshTrigger, activeWorkspaceId, inProgressHint]);

  return {
    activeOrders,
    loading,
    refetch: fetchActiveOrders,
  };
}
